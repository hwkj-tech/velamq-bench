# VelaMQ Bench v2 API

The default API root is `http://127.0.0.1:8088/api/v2`. All paths below are relative to this root. The server runs one local benchmark at a time. A single run can contain HTTP, native WebSocket and MQTT workloads, including parallel workloads across protocols. Target addresses are resolved on the server machine.

Send JSON bodies with `Content-Type: application/json`. The service stores scenarios, workload configurations, profiles and results in SQLite. Request headers, bodies, query strings and broker credentials can appear in saved configurations and exported bundles. Use test credentials, limit access to the console and review bundles before sharing them.

## First run

Start the server, then issue a five-second HTTP test against its built-in health endpoint. This example uses two clients sharing a target rate of ten requests per second.

```sh
api=http://127.0.0.1:8088/api/v2
curl -sS "$api/health"
curl -sS "$api/runs" -H 'Content-Type: application/json' --data-binary @- <<'JSON'
{
  "name": "Local HTTP check",
  "stages": [
    {
      "parallel": {
        "workloads": [
          {
            "kind": "http",
            "name": "Health check",
            "clients": 2,
            "request": {
              "url": "http://127.0.0.1:8088/api/v2/health",
              "method": "GET",
              "expected_status": 200,
              "timeout_ms": 1000
            },
            "load": {
              "total_duration_ms": 5000,
              "message_shape": { "shape": "flat", "rate": 10 },
              "message_rate_scope": "cluster_total"
            }
          }
        ]
      }
    }
  ]
}
JSON
```

A successful start returns HTTP 201 with `run_id`, `specimen` and `state`. Use the returned ID to inspect the run. Run the last command after the test finishes to get final totals.

```sh
run_id=REPLACE_WITH_RETURNED_ID
curl -sS "$api/runs/$run_id"
curl -sS "$api/runs/$run_id/snapshots?limit=1000"
curl -sS "$api/runs/$run_id/report"
```

For a complete local integration test, run `cargo build --bin velamq-bench` and `python3 scripts/smoke.py` from the repository root. The script starts temporary HTTP, WebSocket and MQTT fixtures and uses a separate data directory.

## Scenarios and workloads

`POST /runs` accepts an ad-hoc scenario. To reuse the same definition, send it to `POST /scenarios`, then call `POST /scenarios/{id}/run`. A scenario can have a `name`, `description`, `tags` and an ordered array of `stages`. Include at least one workload. The server generates missing IDs and replaces duplicate workload IDs in a scenario.

Each stage is either `{"parallel":{"workloads":[...]}}` or `{"sequential":{"workloads":[...]}}`. A parallel stage starts all its workloads together. A sequential stage runs them in array order. The next stage starts once the previous stage has finished.

| Workload field | Meaning | Default |
| --- | --- | --- |
| `kind` | `http`, `websocket`, `conn`, `pub` or `sub` | `pub` |
| `clients` | Maximum workers for this workload, 1–100,000 | 100 |
| `sample_interval_ms` | Time between samples, 1–60,000 ms | 1,000 |
| `load.total_duration_ms` | Duration including client startup. Set a positive duration for bounded runs. HTTP and WebSocket require it. | 60,000 |
| `load.connect_shape` | Target new clients per second | Flat 100 |
| `load.message_shape` | Target HTTP requests, WebSocket exchanges or MQTT publishes per second | Flat 1 |
| `load.message_rate_scope` | `per_client` gives each worker the target rate. `cluster_total` shares it among this workload's local clients. | `per_client` |

Both shape fields take a JSON object. Examples below use positive durations and rates in operations per second.

| Shape | Example |
| --- | --- |
| Constant | `{"shape":"flat","rate":20}` |
| Linear ramp, then hold the final rate | `{"shape":"ramp","from":1,"to":20,"duration_ms":5000}` |
| Steps, then hold the last rate | `{"shape":"step","stages":[{"rate":10,"duration_ms":5000},{"rate":20,"duration_ms":5000}]}` |
| Sustained load for a specified interval | `{"shape":"soak","rate":10,"duration_ms":60000}` |
| Repeated peak at the start of each period | `{"shape":"spike","baseline":2,"peak":20,"peak_duration_ms":1000,"period_ms":5000}` |

Rates are targets. Client startup, response times and local resources affect measured throughput. A worker executes one HTTP request or WebSocket exchange at a time. For HTTP and WebSocket, use finite nonnegative rates, at least one positive rate per shape and positive durations. A spike's peak duration must fit within its period.

### HTTP and native WebSocket

Both use an inline `request` object. An HTTP POST workload can look like this.

```json
{
  "kind": "http",
  "clients": 2,
  "request": {
    "url": "http://127.0.0.1:8088/api/v2/health",
    "method": "POST",
    "headers": { "Content-Type": "application/json" },
    "body": "{\"test\":true}",
    "expected_status": null,
    "timeout_ms": 2000
  }
}
```

A native WebSocket workload needs a server that replies to a text message. For a local echo server listening on port 9001, use the following workload.

```json
{
  "kind": "websocket",
  "clients": 2,
  "request": {
    "url": "ws://127.0.0.1:9001/echo",
    "headers": { "X-Test": "echo" },
    "body": "hello",
    "timeout_ms": 2000
  }
}
```

- HTTP accepts `http://` and `https://`. The default method is `GET`. Other methods are `POST`, `PUT`, `PATCH`, `DELETE`, `HEAD` and `OPTIONS`. An absent or null `expected_status` accepts any 2xx response. An integer from 100 to 599 requires an exact match. The client reuses connections, reads the full response and disables redirects.
- Native WebSocket accepts `ws://` and `wss://`. Each worker reuses one connection, sends `body` as text, then waits for the next text or binary response. Ping and Pong frames do not complete an exchange. A received data frame counts as success regardless of its contents. The first exchange includes the handshake. After failure, the next attempt opens a fresh connection.
- Use a host and a nonzero port, or omit the port for the scheme default. URLs must omit credentials and fragments. HTTPS and WSS use system trust roots.
- `headers` accepts up to 128 unique case-insensitive names with string values. The client controls `Host`, `Connection`, `Content-Length`, `Transfer-Encoding`, `Upgrade`, `Sec-WebSocket-Key` and `Sec-WebSocket-Version`.
- `body` is a UTF-8 string up to 1,048,576 bytes. It defaults to an empty string. `timeout_ms` covers one full exchange and accepts 1–300,000 ms, default 5,000.

### MQTT

Create a broker profile using `POST /broker-profiles`. Replace the address and port with those of your test broker.

```json
{
  "name": "Local MQTT",
  "protocol": "mqtt",
  "mqtt_version": "v3_1_1",
  "host": "127.0.0.1",
  "port": 1883,
  "clean_session": true,
  "keepalive_secs": 30,
  "connection_timeout_secs": 5
}
```

Use the returned profile ID in `broker_profile_id`. Test it with `POST /broker-profiles/{id}/test-connection` and check `ok`, `elapsed_ms` and `error`. MQTT versions are `v3_1_1` and `v5_0`. The broker transport can be `mqtt`, `mqtts`, `ws` or `wss`. For MQTT over WebSocket configure the broker's `websocket_path` and choose an MQTT workload.

```json
{
  "kind": "pub",
  "broker_profile_id": "REPLACE_WITH_BROKER_ID",
  "clients": 2,
  "start_number": 1,
  "client_id_template": "bench-{mode}-{i}",
  "topics": { "topic_template": "devices/{i}/events" },
  "qos": "qos1",
  "retain": false,
  "load": {
    "total_duration_ms": 10000,
    "message_shape": { "shape": "flat", "rate": 5 }
  }
}
```

- `conn` establishes connections, `pub` publishes and `sub` subscribes. Use matching topics and distinct client IDs when combining publishers and subscribers. `{i}` expands to the client number and `{mode}` to the workload kind. QoS values are `qos0`, `qos1` and `qos2`.
- To set message size and embed a latency timestamp, send `{"name":"Test payload","kind":{"kind":"fixed_bytes","size":256,"with_timestamp":true}}` to `POST /payload-profiles`, then set `payload_profile_id` on the workloads. Subscriber latency requires a compatible publisher timestamp. Use at least 40 bytes for a timestamped payload.
- For a JSON payload send `{"name":"Device events","kind":{"kind":"json_template","template":"{\"device\":\"{{id}}\",\"time\":{{ts}},\"seq\":{{counter}}}","vars":{"id":"client_id","ts":"now_ms"}}}` to `POST /payload-profiles`. The template supports `client_id`, `now_ms`, `now_iso` and `counter`. Quote string variables in the template. The `vars` object maps custom names to these sources. Use `{}` when no aliases are needed.
- For a zero-padded decimal counter send `{"name":"Sequence","kind":{"kind":"counter","width":8}}`. Sequences start at 1 for each publisher. CSV replay is unavailable.
- MQTT supports `network_bind_mode` values `system`, `auto_random`, `auto_round_robin`, `manual_random` and `manual_round_robin`. For manual selection, supply `bind_interfaces` from `GET /network-interfaces`.

## Running and monitoring

| Method and path | Behavior |
| --- | --- |
| `GET /health`, `POST /health` | Return `{"status":"ok"}` |
| `GET /runtime/state` | Return `active_run_id` and current runtime `state` |
| `GET /runs?limit=50` | List runs, optionally filtering by `scenario_id` or `status` |
| `GET /runs/{id}` | Fetch metadata and frozen workloads |
| `PATCH /runs/{id}` | Edit `name`, `description` or `tags` |
| `POST /runs/{id}/stop` | Request cancellation, then poll the run for its terminal status |
| `DELETE /runs/{id}` | Remove the run and its stored measurements |
| `GET /runs/{id}/snapshots` | Read persisted samples in insertion order |
| `GET /runs/{id}/events` | Subscribe to server-sent events |
| `GET /runs/{id}/annotations`, `POST /runs/{id}/annotations` | List or add notes |
| `POST /scenarios/{id}/baseline` | Send `{"run_id":"..."}` to set the baseline or `{"run_id":null}` to clear it |

Run states include `pending`, `running`, `completed`, `stopped` and `failed`. A completed run can contain failed exchanges. Check the error counters before drawing conclusions. Starting another run while one is active returns HTTP 400. The runtime can temporarily show `stopping` while the engine releases workers.

Each run workload has its own `id`, source `workload_id`, `kind` and `config_snapshot_json`. Parse this last field as JSON to recover the workload definition. Supply the run workload's `id` as `run_workload_id` when filtering snapshots.

Snapshot query parameters are `run_workload_id`, `since_ms` (inclusive elapsed time) and `limit` (default 1,000, maximum 20,000). The event stream uses the same parameters for replay. Live events cover the full run. Deduplicate replayed samples by workload ID and timestamp. A `lagged` event reports skipped messages in `skipped`. Fetch stored snapshots to fill gaps.

| SSE event | JSON data fields |
| --- | --- |
| `run_state` | `run` containing runtime state |
| `workload_metric` | `run_workload_id`, `snapshot` |
| `workload_log` | Optional `run_workload_id`, `log` |
| `annotation` | `annotation` |

## Measurements and reports

`GET /runs/{id}/report` returns `run`, `stats` and all saved `snapshots`. The summary's `run.mode` is `mixed` when multiple protocol families are present. The compatibility field `run.config` describes one workload. Read `GET /runs/{id}` for every workload.

| Sample field | HTTP and WebSocket | MQTT |
| --- | --- | --- |
| `connected` | Active HTTP workers or open WebSocket connections | Online MQTT clients |
| `published` | Attempts started | Publications queued by the client |
| `received` | Successful responses | Messages delivered to subscribers |
| `errors` | Timeouts, network/protocol failures or unexpected HTTP status | Client and connection errors |
| `latency_count` | Finished attempts with measured round-trip time, including failures | Received messages with valid timestamps |

Counters are cumulative within each run workload. `connected` is instantaneous. `publish_rate`, `receive_rate`, `connect_rate` and `error_rate` are per-second rates over a sampling interval. `error_rate` is a count per second. Cancellation at a deadline or manual stop can leave started attempts without a recorded outcome.

Totals sum each workload's final counters. Average send and receive rates use total run duration. Peak rates add overlapping sample intervals. `elapsed_ms` is relative to the run start. Latencies are in milliseconds. Each snapshot includes window percentiles and a cumulative sample count. The report weights averages by sample count and estimates multi-window percentiles from merged histogram bucket upper bounds, capped at the observed maximum. Historical runs without histograms use the highest recorded window percentile.

Download `GET /runs/{id}/report.csv` for summary and raw samples. `GET /runs/{id}/report.svg` and `GET /runs/{id}/report.pdf` include charts with time-aligned rates and grouped latency samples. Set `?lang=zh-CN` for Chinese labels. The default is English.

## Saved definitions and bundles

- `GET /templates?limit=80` lists read-only MQTT presets. The Web console also provides HTTP and WebSocket examples.
- `/scenarios`, `/broker-profiles` and `/payload-profiles` support `GET` to list and `POST` to save. Their `/{id}` routes support `GET`, `PATCH` and `DELETE`. Send the full definition on `PATCH` because omitted fields receive defaults.
- `POST /bundles/export` accepts `{"run_ids":["..."],"include_snapshots":true,"format":"zip"}`. Use `"json"` for a JSON bundle. The bundle includes referenced scenarios, profiles, run data and annotations.
- `POST /bundles/import?conflict=rename` accepts an `application/zip` archive containing `bundle.json`, a raw JSON bundle or a JSON wrapper `{"bundle":{...},"conflict":"rename"}`. The upload limit is 64 MiB. An uncompressed `bundle.json` inside ZIP must fit within 256 MiB. Conflict policies are `skip` (default), `rename` and `overwrite`.
- The deprecated `/api/bench/*` endpoints remain available for existing MQTT integrations. Use `/api/v2` for new integrations.
