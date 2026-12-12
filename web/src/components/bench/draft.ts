import type { BenchConfig, BrokerProfile, BrokerProtocol, LoadShape, RequestConfig, ScenarioStage, Workload, WorkloadKind } from '@/api/types';
import { api } from '@/api/client';
import { protocol } from '@/components/run/metrics';
import { useProfilesStore } from '@/stores/profiles';

export type Protocol = ReturnType<typeof protocol>;
export const methods = ['GET', 'POST', 'PUT', 'PATCH', 'DELETE', 'HEAD', 'OPTIONS'];
export const ports: Record<BrokerProtocol, number> = { mqtt: 1883, mqtts: 8883, ws: 8083, wss: 8084 };
export const localTarget = (import.meta.env.DEV ? 'http://127.0.0.1:8088' : location.origin) + '/api/v2/health';

export function defaultRequest(ws = false): RequestConfig {
  return {
    url: ws ? 'ws://127.0.0.1:9001/echo' : localTarget,
    method: 'GET',
    headers: ws ? {} : { Accept: 'application/json' },
    body: ws ? 'ping' : '',
    timeout_ms: 5000,
    expected_status: null,
  };
}

export function newWorkload(kind: WorkloadKind = 'http'): Workload {
  const id = crypto.randomUUID?.() ?? String(Date.now()) + Math.random().toString(36).slice(2);
  return {
    id, kind, name: '', broker_profile_id: '', payload_profile_id: null,
    request: kind === 'http' || kind === 'websocket' ? defaultRequest(kind === 'websocket') : null,
    clients: 10, start_number: 1, client_id_template: 'vela-' + id.slice(-5) + '-{mode}-{i}',
    topics: { topic_template: 'velamq/bench/{i}', partitions: 1, group_strategy: 'client_id' },
    qos: 'qos0', retain: false,
    load: {
      connect_shape: { shape: 'flat', rate: 100 },
      message_shape: kind === 'http'
        ? { shape: 'ramp', from: 10, to: 100, duration_ms: 30000 }
        : { shape: 'flat', rate: 10 },
      message_rate_scope: 'cluster_total',
      total_duration_ms: 60000,
    },
    network_bind_mode: kind === 'http' || kind === 'websocket' ? 'system' : (localStorage.getItem('velamq.defaultBindMode') || 'system'), bind_interfaces: [], sample_interval_ms: 1000,
  };
}

export interface Entry {
  job: Workload;
  headers: Array<{ enabled: boolean; key: string; value: string }>;
  broker: Pick<BrokerProfile, 'protocol' | 'host' | 'port' | 'mqtt_version' | 'websocket_path'>;
  payload: { size: number; with_timestamp: boolean } | null;
}

export function edit(job = newWorkload()): Entry {
  if (protocol(job.kind) !== 'MQTT') job.request ??= defaultRequest(job.kind === 'websocket');
  const headers = Object.entries(job.request?.headers ?? {}).map(([key, value]) => ({ enabled: true, key, value }));
  return {
    job,
    headers: [...headers, { enabled: true, key: '', value: '' }],
    broker: { host: '127.0.0.1', port: 1883, protocol: 'mqtt', mqtt_version: 'v3_1_1', websocket_path: '/mqtt' },
    payload: null,
  };
}

export function useMqttTemplate(c: BenchConfig): Entry {
  const entry = edit(newWorkload(c.mode));
  const { job, broker } = entry;
  Object.assign(broker, { host: c.host, port: c.port, protocol: c.protocol, websocket_path: c.websocket_path || '/mqtt' });
  Object.assign(job, {
    clients: c.clients, start_number: c.start_number, client_id_template: c.client_id_template, qos: c.qos,
    retain: c.retain, bind_interfaces: c.bind_interfaces, network_bind_mode: c.network_bind_mode,
    sample_interval_ms: c.sample_interval_ms,
  });
  job.topics.topic_template = c.topic;
  job.load = {
    connect_shape: { shape: 'flat', rate: c.connect_rate || c.clients },
    message_shape: { shape: 'flat', rate: c.message_interval_ms ? 1000 / c.message_interval_ms : 1 },
    message_rate_scope: 'per_client', total_duration_ms: c.duration_secs * 1000 || 60000,
  };
  if (c.mode === 'pub') entry.payload = { size: c.payload_size, with_timestamp: c.payload_timestamp };
  return entry;
}

export function stageJobs(stage: ScenarioStage) {
  return 'parallel' in stage ? stage.parallel.workloads : stage.sequential.workloads;
}

export function operation(job: Workload) {
  if (job.kind === 'http') return job.request?.method ?? 'HTTP';
  return job.kind === 'websocket' ? 'WebSocket' : 'MQTT ' + job.kind.toUpperCase();
}

export function targetName(entry: Entry) {
  const { job } = entry;
  if (job.request) {
    try {
      const url = new URL(job.request.url);
      return operation(job) + ' ' + url.host + url.pathname;
    } catch { return operation(job); }
  }
  const host = useProfilesStore().brokers.find(b => b.id === job.broker_profile_id)?.host || entry.broker.host;
  return operation(job) + ' ' + host;
}

export async function resolveBroker(entry: Entry) {
  const profiles = useProfilesStore();
  if (entry.job.broker_profile_id) {
    if (!profiles.brokers.some(b => b.id === entry.job.broker_profile_id)) throw new Error('Broker profile not found');
    return entry.job.broker_profile_id;
  }
  const { host, port, protocol, mqtt_version, websocket_path } = entry.broker;
  const path = protocol === 'ws' || protocol === 'wss' ? websocket_path || '/mqtt' : null;
  // Only reuse an identical anonymous profile. Never pick credentials by host.
  let match = profiles.brokers.find(b => b.host === host && b.port === port && b.protocol === protocol &&
    (b.websocket_path ?? null) === path && b.mqtt_version === mqtt_version && !b.tls &&
    (!b.auth || b.auth.kind === 'none') && !b.last_will && b.clean_session && b.keepalive_secs === 30 &&
    b.connection_timeout_secs === 10 && !b.mqtt5);
  if (!match) {
    match = await api.createBroker({ host, port, protocol, mqtt_version, websocket_path: path });
    profiles.brokers.unshift(match);
  }
  entry.job.broker_profile_id = match.id;
  return match.id;
}

export async function prepare(entry: Entry): Promise<Workload> {
  const { job, headers, payload } = entry;
  if (job.request) {
    job.request.headers = Object.fromEntries(headers.filter(h => h.enabled && h.key.trim()).map(h => [h.key.trim(), h.value]));
    job.broker_profile_id = '';
  } else {
    await resolveBroker(entry);
    if (payload && job.kind === 'pub' && !job.payload_profile_id) {
      const profiles = useProfilesStore();
      let match = profiles.payloads.find(p => p.kind.kind === 'fixed_bytes' && p.kind.size === payload.size && p.kind.with_timestamp === payload.with_timestamp);
      if (!match) {
        match = await api.createPayload({ name: payload.size + ' B', kind: { kind: 'fixed_bytes', ...payload } });
        profiles.payloads.unshift(match);
      }
      job.payload_profile_id = match.id;
    }
  }
  return { ...job, payload_profile_id: job.kind === 'pub' ? job.payload_profile_id ?? null : null, name: job.name.trim() || operation(job) };
}

export function shapePreset(shape: LoadShape['shape'], duration: number): LoadShape {
  const half = Math.max(1, Math.round(duration / 2));
  switch (shape) {
    case 'flat': return { shape, rate: 100 };
    case 'ramp': return { shape, from: 10, to: 100, duration_ms: half };
    case 'step': return { shape, stages: [{ rate: 25, duration_ms: half }, { rate: 100, duration_ms: half }] };
    case 'spike': return { shape, baseline: 10, peak: 100, peak_duration_ms: Math.max(1, Math.round(half / 4)), period_ms: half };
    case 'soak': return { shape, rate: 50, duration_ms: duration };
  }
}
