import type { MetricSnapshot, Run, RunWorkload, Workload, WorkloadKind } from '@/api/types';

export function protocol(kind: WorkloadKind) {
  if (kind === 'http') return 'HTTP';
  if (kind === 'websocket') return 'WebSocket';
  return 'MQTT';
}

export function runProtocols(run: Run) {
  return [...new Set(run.workloads.map(({ kind }) => protocol(kind)))];
}

export function workloadConfig(workload: RunWorkload): Partial<Workload> {
  try {
    return JSON.parse(workload.config_snapshot_json) ?? {};
  } catch {
    return {};
  }
}

export function workloadName(workload: RunWorkload) {
  return workloadConfig(workload).name || workload.workload_id;
}

export function measureLabels(workloads: RunWorkload[], tr: (zh: string, en: string) => string) {
  const protocols = new Set(workloads.map(({ kind }) => protocol(kind)));
  const http = protocols.size === 1 && protocols.has('HTTP');
  const mqtt = protocols.size === 1 && protocols.has('MQTT');
  const requests = !protocols.has('MQTT');
  return {
    sent: http ? tr('请求总数', 'Requests') : mqtt ? tr('发布总数', 'Published') : tr('发送总数', 'Sent'),
    received: requests ? tr('成功响应', 'Successful replies') : tr('接收总数', 'Received'),
    publishRate: http ? tr('请求/秒', 'Requests/s') : mqtt ? tr('发布/秒', 'Published/s') : tr('发送/秒', 'Sent/s'),
    receiveRate: requests ? tr('成功响应/秒', 'Successful replies/s') : tr('接收/秒', 'Received/s'),
    connected: mqtt ? tr('在线连接', 'Connected') : tr('活跃客户端', 'Active clients'),
    connectRate: http ? tr('启动客户端/秒', 'Clients started/s') : tr('连接/秒', 'Connections/s'),
  };
}

export function durationLabel(ms: number) {
  const seconds = ms / 1000;
  if (seconds < 60) return `${Number(seconds.toFixed(1))} s`;
  return `${Math.floor(seconds / 60)} min ${Math.floor(seconds % 60)} s`;
}

export function formatLatency(ms: number) {
  return ms ? `${Number(ms.toFixed(3)).toLocaleString(undefined, { maximumFractionDigits: 3 })} ms` : '—';
}

export function peak(samples: MetricSnapshot[], key: 'latency_p95_ms' | 'latency_p99_ms' | 'connected') {
  return samples.reduce((max, sample) => Math.max(max, sample[key]), 0);
}

// Older databases recorded elapsed_ms relative to the start of each workload.
export function alignSamples(samples: MetricSnapshot[]) {
  const first = samples[0];
  if (!first) return samples;
  const offsets = new Map<string, number>();
  const origin = Date.parse(first.ts) - first.elapsed_ms;
  return samples.map((sample) => {
    const id = sample.run_workload_id ?? '';
    let offset = offsets.get(id);
    if (offset === undefined) {
      const gap = Date.parse(sample.ts) - origin - sample.elapsed_ms;
      offset = sample.elapsed_ms < 250 && gap >= 250 ? gap : 0;
      offsets.set(id, offset);
    }
    return offset ? { ...sample, elapsed_ms: sample.elapsed_ms + offset } : sample;
  });
}

// The backend emits cumulative counters and interval rates per workload.
// Coalesce ticks close in time, keep each workload's most recent counters,
// and show the highest measured window percentile, never a mean of percentiles.
export function aggregateSeries(samples: MetricSnapshot[]): MetricSnapshot[] {
  if (!samples.length || samples.every((sample) => sample.run_workload_id === samples[0]?.run_workload_id)) {
    return samples;
  }
  const latest = new Map<string, MetricSnapshot>();
  const series: MetricSnapshot[] = [];
  const queue = [...samples].sort((a, b) => a.elapsed_ms - b.elapsed_ms);
  for (let i = 0; i < queue.length;) {
    const start = queue[i]!;
    const window: MetricSnapshot[] = [];
    const updated = new Set<string>();
    while (i < queue.length && queue[i]!.elapsed_ms - start.elapsed_ms < 50) {
      const id = queue[i]!.run_workload_id ?? '';
      if (updated.has(id)) break;
      updated.add(id);
      const sample = queue[i++]!;
      latest.set(sample.run_workload_id ?? '', sample);
      window.push(sample);
    }
    const last = window[window.length - 1]!;
    const current: MetricSnapshot = {
      ...last, run_workload_id: null, connected: 0, published: 0, received: 0, errors: 0,
      publish_rate: 0, receive_rate: 0, connect_rate: 0, error_rate: 0, latency_count: 0,
      latency_avg_ms: 0, latency_min_ms: 0, latency_max_ms: 0,
      latency_p50_ms: 0, latency_p90_ms: 0, latency_p95_ms: 0, latency_p99_ms: 0, latency_p999_ms: 0,
      latency_histogram: [], latency_window_count: 0, latency_window_sum_us: 0,
    };
    for (const sample of latest.values()) {
      current.connected += sample.connected;
      current.published += sample.published;
      current.received += sample.received;
      current.errors += sample.errors;
      current.latency_count += sample.latency_count;
      if (sample.connected || updated.has(sample.run_workload_id ?? '')) {
        current.publish_rate += sample.publish_rate;
        current.receive_rate += sample.receive_rate;
        current.connect_rate += sample.connect_rate;
        current.error_rate += sample.error_rate;
      }
    }
    for (const sample of window) {
      for (const key of ['latency_avg_ms', 'latency_p50_ms', 'latency_p90_ms', 'latency_p95_ms', 'latency_p99_ms', 'latency_p999_ms', 'latency_max_ms'] as const) {
        current[key] = Math.max(current[key], sample[key]);
      }
      if (sample.latency_min_ms > 0) current.latency_min_ms = Math.min(current.latency_min_ms || Infinity, sample.latency_min_ms);
      current.latency_histogram!.push(...(sample.latency_histogram ?? []));
      current.latency_window_count! += sample.latency_window_count ?? 0;
      current.latency_window_sum_us! += sample.latency_window_sum_us ?? 0;
    }
    if (current.latency_window_count) {
      current.latency_avg_ms = (current.latency_window_sum_us ?? 0) / current.latency_window_count / 1000;
    }
    series.push(current);
  }
  return series;
}
