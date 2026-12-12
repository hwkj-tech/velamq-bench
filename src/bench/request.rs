//! HTTP and native WebSocket request/response workloads.
//! A workload shares its HTTP pool and TLS roots. Each WebSocket worker owns
//! one connection and allows only one outstanding exchange on that connection.
use std::{
    sync::{
        Arc,
        atomic::{AtomicU64, Ordering},
    },
    time::Duration,
};

use anyhow::{Context, Result, anyhow, ensure};
use futures_util::{SinkExt, StreamExt};
use reqwest::{
    Client, Method, Url,
    header::{HeaderMap, HeaderName, HeaderValue},
};
use tokio::{
    net::TcpStream,
    sync::{Mutex, watch},
    time::{Instant, sleep, timeout},
};
use tokio_tungstenite::{
    Connector, MaybeTlsStream, WebSocketStream, connect_async_tls_with_config,
    tungstenite::{Message, client::IntoClientRequest},
};

use super::BenchManager;
use crate::{
    model::{LoadProfile, LoadShape, RateScope, RequestConfig, Workload, WorkloadKind},
    runtime::{load_clock::LoadClock, sampler::WorkloadSampler},
};

type Socket = WebSocketStream<MaybeTlsStream<TcpStream>>;

impl Workload {
    pub fn validate_request(&self) -> Result<()> {
        if self.kind.is_request() {
            self.parse_request()?;
        }
        Ok(())
    }

    fn parse_request(&self) -> Result<(&RequestConfig, Url, Method, HeaderMap)> {
        let spec = self
            .request
            .as_ref()
            .context("request configuration is required")?;
        let url = Url::parse(&spec.url).context("invalid request URL")?;
        let ws = self.kind == WorkloadKind::Websocket;
        if ws {
            ensure!(
                matches!(url.scheme(), "ws" | "wss"),
                "WebSocket URL must use ws:// or wss://"
            );
        } else {
            ensure!(
                matches!(url.scheme(), "http" | "https"),
                "HTTP URL must use http:// or https://"
            );
        }
        ensure!(
            url.has_host() && url.port() != Some(0),
            "invalid host or port"
        );
        ensure!(
            url.username().is_empty() && url.password().is_none() && url.fragment().is_none(),
            "request URL must not include credentials or a fragment"
        );
        url.as_str()
            .parse::<axum::http::Uri>()
            .context("invalid request URI")?;
        let method = if ws {
            Method::GET
        } else {
            ensure!(
                spec.expected_status
                    .is_none_or(|code| (100..=599).contains(&code)),
                "expected_status must be 100..599 or null"
            );
            let method = spec.method.to_ascii_uppercase();
            ensure!(
                matches!(
                    method.as_str(),
                    "GET" | "POST" | "PUT" | "PATCH" | "DELETE" | "HEAD" | "OPTIONS"
                ),
                "unsupported HTTP method"
            );
            method.parse()?
        };
        let mut headers = HeaderMap::new();
        ensure!(
            spec.headers.len() <= 128,
            "at most 128 request headers are supported"
        );
        for (name, value) in &spec.headers {
            let key = HeaderName::from_bytes(name.as_bytes()).context("invalid header name")?;
            ensure!(
                !matches!(
                    key.as_str(),
                    "content-length"
                        | "transfer-encoding"
                        | "host"
                        | "connection"
                        | "upgrade"
                        | "sec-websocket-key"
                        | "sec-websocket-version"
                ),
                "header {key} is managed by the client"
            );
            let mut value = HeaderValue::from_str(value).context("invalid header value")?;
            value.set_sensitive(true);
            ensure!(
                headers.insert(key, value).is_none(),
                "duplicate header name"
            );
        }
        ensure!(
            (1..=300_000).contains(&spec.timeout_ms),
            "timeout_ms must be 1..300000"
        );
        ensure!(
            (1..=100_000).contains(&self.clients),
            "clients must be 1..100000"
        );
        ensure!(
            (1..=60_000).contains(&self.sample_interval_ms),
            "sample_interval_ms must be 1..60000"
        );
        ensure!(
            self.load.total_duration_ms > 0,
            "total_duration_ms must be positive"
        );
        ensure!(
            spec.body.len() <= 1_048_576,
            "request body must be <= 1048576 bytes"
        );
        ensure!(
            valid_shape(&self.load.message_shape),
            "invalid request rate or duration"
        );
        ensure!(
            valid_shape(&self.load.connect_shape),
            "invalid client launch rate or duration"
        );
        Ok((spec, url, method, headers))
    }
}

fn valid_shape(shape: &LoadShape) -> bool {
    let rate = |r: f64| r.is_finite() && r >= 0.0;
    match shape {
        LoadShape::Flat { rate: r } => rate(*r) && *r > 0.0,
        LoadShape::Soak {
            rate: r,
            duration_ms,
        } => rate(*r) && *r > 0.0 && *duration_ms > 0,
        LoadShape::Ramp {
            from,
            to,
            duration_ms,
        } => rate(*from) && rate(*to) && from.max(*to) > 0.0 && *duration_ms > 0,
        LoadShape::Step { stages } => {
            stages.iter().any(|s| s.rate > 0.0)
                && stages.iter().all(|s| rate(s.rate) && s.duration_ms > 0)
        }
        LoadShape::Spike {
            baseline,
            peak,
            peak_duration_ms,
            period_ms,
        } => {
            rate(*baseline)
                && rate(*peak)
                && *peak > 0.0
                && *peak_duration_ms > 0
                && peak_duration_ms <= period_ms
        }
    }
}

enum Transport {
    Http {
        client: Client,
        template: reqwest::Request,
        expected: Option<u16>,
    },
    WebSocket {
        url: Url,
        headers: HeaderMap,
        body: String,
        connector: Option<Connector>,
    },
}

pub(super) struct PreparedRequest {
    transport: Transport,
    timeout: Duration,
    errors: AtomicU64,
}

impl PreparedRequest {
    pub(super) fn prepare(workload: &Workload) -> Result<Option<Arc<Self>>> {
        if !workload.kind.is_request() {
            return Ok(None);
        }
        let (spec, url, method, headers) = workload.parse_request()?;
        crate::install_crypto_provider();
        let transport = if workload.kind == WorkloadKind::Http {
            let client = Client::builder()
                .redirect(reqwest::redirect::Policy::none())
                .retry(reqwest::retry::never())
                .no_proxy()
                .build()?;
            let mut builder = client.request(method, url).headers(headers);
            if !spec.body.is_empty() {
                builder = builder.body(spec.body.clone());
            }
            Transport::Http {
                client,
                template: builder.build().map_err(|err| err.without_url())?,
                expected: spec.expected_status,
            }
        } else {
            let connector = if url.scheme() == "wss" {
                let mut roots = rustls::RootCertStore::empty();
                roots.add_parsable_certificates(rustls_native_certs::load_native_certs().certs);
                ensure!(!roots.is_empty(), "no system CA certificates found");
                let tls = rustls::ClientConfig::builder()
                    .with_root_certificates(roots)
                    .with_no_client_auth();
                Some(Connector::Rustls(Arc::new(tls)))
            } else {
                None
            };
            Transport::WebSocket {
                url,
                headers,
                body: spec.body.clone(),
                connector,
            }
        };
        Ok(Some(Arc::new(Self {
            transport,
            timeout: Duration::from_millis(spec.timeout_ms),
            errors: AtomicU64::new(0),
        })))
    }

    async fn exchange(&self, socket: &mut Option<Socket>, sampler: &WorkloadSampler) -> Result<()> {
        match &self.transport {
            Transport::Http {
                client,
                template,
                expected,
            } => {
                let request = template.try_clone().context("cannot clone request")?;
                let mut response = client
                    .execute(request)
                    .await
                    .map_err(|err| err.without_url())?;
                let status = response.status();
                // Measure the entire response without buffering it in memory.
                while response
                    .chunk()
                    .await
                    .map_err(|err| err.without_url())?
                    .is_some()
                {}
                ensure!(
                    expected.map_or_else(|| status.is_success(), |code| code == status.as_u16()),
                    "unexpected HTTP status {}",
                    status.as_u16()
                );
            }
            Transport::WebSocket {
                url,
                headers,
                body,
                connector,
            } => {
                if socket.is_none() {
                    let mut handshake = url
                        .as_str()
                        .into_client_request()
                        .map_err(|_| anyhow!("invalid WebSocket URI"))?;
                    handshake.headers_mut().extend(headers.clone());
                    let (stream, _) =
                        connect_async_tls_with_config(handshake, None, true, connector.clone())
                            .await
                            .map_err(|err| match err {
                                tokio_tungstenite::tungstenite::Error::Http(response) => anyhow!(
                                    "WebSocket handshake returned {}",
                                    response.status().as_u16()
                                ),
                                _ => anyhow!("WebSocket connection or handshake failed"),
                            })?;
                    *socket = Some(stream);
                    sampler.client_connected();
                }
                let stream = socket.as_mut().context("WebSocket disconnected")?;
                stream
                    .send(Message::Text(body.clone()))
                    .await
                    .map_err(|_| anyhow!("WebSocket send failed"))?;
                loop {
                    match stream.next().await {
                        Some(Ok(Message::Text(_) | Message::Binary(_))) => break,
                        // tungstenite queues the matching Pong when reading a Ping.
                        Some(Ok(Message::Ping(_) | Message::Pong(_) | Message::Frame(_))) => {
                            continue;
                        }
                        _ => return Err(anyhow!("WebSocket closed before receiving a response")),
                    }
                }
            }
        }
        Ok(())
    }

    pub(super) async fn launch(
        self: Arc<Self>,
        manager: Arc<BenchManager>,
        counters: Arc<WorkloadSampler>,
        handles: Arc<Mutex<Vec<tokio::task::JoinHandle<()>>>>,
        clients: usize,
        load: LoadProfile,
        mut stop: watch::Receiver<bool>,
    ) {
        let launch = RequestPacer::new(LoadClock::new(load.connect_shape));
        let clock = LoadClock::new(load.message_shape);
        let shared = Arc::new(RequestPacer::new(clock.clone()));
        for _ in 0..clients {
            tokio::select! {
                biased;
                _ = stop.changed() => break,
                _ = launch.acquire() => {}
            }
            let pacer = match load.message_rate_scope {
                RateScope::ClusterTotal => Arc::clone(&shared),
                RateScope::PerClient => Arc::new(RequestPacer::new(clock.clone())),
            };
            let handle = tokio::spawn(Arc::clone(&self).run(
                Arc::clone(&manager),
                Arc::clone(&counters),
                pacer,
                stop.clone(),
            ));
            handles.lock().await.push(handle);
        }
    }

    async fn run(
        self: Arc<Self>,
        manager: Arc<BenchManager>,
        counters: Arc<WorkloadSampler>,
        pacer: Arc<RequestPacer>,
        mut stop: watch::Receiver<bool>,
    ) {
        let http = matches!(&self.transport, Transport::Http { .. });
        if http {
            counters.client_connected();
        }
        let mut socket: Option<Socket> = None;
        while !*stop.borrow() {
            let permit = pacer.acquire();
            tokio::pin!(permit);
            loop {
                tokio::select! {
                    biased;
                    _ = stop.changed() => break,
                    _ = &mut permit => break,
                    frame = async { socket.as_mut().unwrap().next().await }, if socket.is_some() => {
                        // While idle, service ping/pong and discard unsolicited frames.
                        if !matches!(frame, Some(Ok(ref msg)) if !msg.is_close()) {
                            socket = None;
                            counters.client_disconnected();
                        }
                    }
                }
            }
            if *stop.borrow() {
                break;
            }
            let started = Instant::now();
            counters.published();
            let result = tokio::select! {
                biased;
                _ = stop.changed() => break,
                result = timeout(self.timeout, self.exchange(&mut socket, &counters)) => {
                    result.unwrap_or_else(|_| Err(anyhow!("timeout after {} ms", self.timeout.as_millis())))
                }
            };
            counters.latency(started.elapsed());
            if let Err(err) = result {
                if socket.take().is_some() {
                    counters.client_disconnected();
                }
                counters.error();
                let n = self.errors.fetch_add(1, Ordering::Relaxed) + 1;
                if n <= 5 || n.is_power_of_two() {
                    let protocol = if http { "HTTP" } else { "WebSocket" };
                    manager
                        .push_log("error", format!("{protocol} request error #{n}: {err}"))
                        .await;
                }
            } else {
                counters.received();
            }
        }
        if http || socket.is_some() {
            counters.client_disconnected();
        }
        if let Some(mut stream) = socket {
            let _ = timeout(Duration::from_millis(100), stream.close(None)).await;
        }
    }
}

// The mutex is FIFO and is held only while waiting for the next send slot,
// never across network I/O. Sample a changing curve frequently, even when a
// ramp starts at zero, and bound catch-up after a slow response.
struct RequestPacer {
    clock: LoadClock,
    state: Mutex<(Instant, f64)>,
}

impl RequestPacer {
    fn new(clock: LoadClock) -> Self {
        Self {
            clock,
            state: Mutex::new((Instant::now(), 1.0)),
        }
    }

    async fn acquire(&self) {
        let mut state = self.state.lock().await;
        loop {
            let now = Instant::now();
            let rate = self.clock.instant_rate(now);
            let elapsed = now.duration_since(state.0).as_secs_f64();
            state.0 = now;
            if rate == 0.0 {
                state.1 = 1.0;
                sleep(Duration::from_millis(10)).await;
                continue;
            }
            state.1 = (state.1 + elapsed * rate).min(1.0 + 0.002 * rate);
            if state.1 >= 1.0 {
                state.1 -= 1.0;
                return;
            }
            sleep(Duration::from_secs_f64(((1.0 - state.1) / rate).min(0.02))).await;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{BrokerProfile, BrokerProtocol, MqttVersion};
    use crate::storage::Storage;

    fn http() -> Workload {
        Workload {
            kind: WorkloadKind::Http,
            request: Some(RequestConfig {
                url: "https://example.test:8443/path?key=secret".into(),
                method: "post".into(),
                headers: [("Authorization".into(), "Bearer secret".into())].into(),
                body: "secret".into(),
                expected_status: Some(201),
                ..Default::default()
            }),
            ..Default::default()
        }
    }

    #[test]
    fn endpoint_summary_omits_request_secrets() {
        let workload = http();
        workload.validate_request().unwrap();
        let config = workload.summary_config();
        assert_eq!(config.mode, WorkloadKind::Http);
        assert_eq!(config.protocol, BrokerProtocol::Https);
        assert_eq!(config.host, "example.test");
        assert_eq!(config.port, 8443);
        assert_eq!(config.topic, "POST");
        assert!(!serde_json::to_string(&config).unwrap().contains("secret"));
    }

    #[test]
    fn invalid_requests_fail_before_start() {
        let mut workload = http();
        for url in [
            "ws://example.test",
            "http://alice:password@example.test/",
            "http://example.test:0/",
        ] {
            workload.request.as_mut().unwrap().url = url.into();
            assert!(workload.validate_request().is_err());
        }
        let mut workload = http();
        workload
            .request
            .as_mut()
            .unwrap()
            .headers
            .insert("Host".into(), "example.test".into());
        assert!(workload.validate_request().is_err());
        let mut workload = http();
        workload.kind = WorkloadKind::Websocket;
        assert!(workload.validate_request().is_err());
        workload.request.as_mut().unwrap().url = "wss://example.test".into();
        workload.validate_request().unwrap();
        workload.sample_interval_ms = 0;
        assert!(workload.validate_request().is_err());
        let mut workload = http();
        workload.load.total_duration_ms = 0;
        assert!(workload.validate_request().is_err());
        let mut workload = http();
        workload.request.as_mut().unwrap().expected_status = Some(600);
        assert!(workload.validate_request().is_err());
    }

    #[tokio::test]
    async fn no_fallback_when_a_broker_has_been_deleted() {
        let file = std::env::temp_dir().join(format!("bench-{}.sqlite3", uuid::Uuid::new_v4()));
        let manager = BenchManager::new(Storage::new(&file).await.unwrap());
        let workload = Workload {
            broker_profile_id: "removed".into(),
            ..Default::default()
        };
        let err = manager
            .legacy_config_from_workload(&workload)
            .await
            .unwrap_err();
        assert!(err.to_string().contains("broker profile"));
        assert!(
            BrokerProfile {
                mqtt_version: MqttVersion::V5_0,
                keepalive_secs: 1,
                ..Default::default()
            }
            .validate()
            .is_err()
        );
        std::fs::remove_file(file).unwrap();
    }
}
