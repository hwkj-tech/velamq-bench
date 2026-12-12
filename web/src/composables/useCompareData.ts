import { computed, ref, shallowRef } from 'vue';
import { api, apiGet } from '@/api/client';
import type { MetricSnapshot, Run } from '@/api/types';
import { aggregateSeries, alignSamples } from '@/components/run/metrics';

export interface ReportStats {
  duration_ms: number;
  max_connected: number;
  total_published: number;
  total_received: number;
  total_errors: number;
  avg_publish_rate: number;
  avg_receive_rate: number;
  avg_error_rate: number;
  latency_avg_ms: number;
  latency_p95_ms: number;
  latency_p99_ms: number;
}

export interface CompareRunData {
  run: Run;
  stats: ReportStats;
  snapshots: MetricSnapshot[];
}

export function loadReport(id: string) {
  return apiGet<{ stats: ReportStats; snapshots: MetricSnapshot[] }>(`/api/v2/runs/${id}/report`);
}

export function useCompareData() {
  const items = shallowRef<CompareRunData[]>([]);
  const loading = ref(false);
  const error = ref('');
  let revision = 0;

  const stats = computed(() =>
    items.value.map(({ run, stats }) => ({
      run,
      published: stats.total_published,
      received: stats.total_received,
      p95: stats.latency_p95_ms,
      p99: stats.latency_p99_ms,
      errorRate: stats.avg_error_rate,
      publishRate: stats.avg_publish_rate,
    })),
  );

  async function load(ids: string[]) {
    const current = ++revision;
    loading.value = ids.length > 0;
    error.value = '';
    items.value = [];
    try {
      const next = await Promise.all(ids.map(async (id) => {
        const [run, report] = await Promise.all([api.run(id), loadReport(id)]);
        const snapshots = aggregateSeries(alignSamples(report.snapshots));
        return { run, stats: report.stats, snapshots };
      }));
      if (revision === current) items.value = next;
    } catch (err) {
      if (revision === current) error.value = err instanceof Error ? err.message : String(err);
    } finally {
      if (revision === current) loading.value = false;
    }
  }

  return { items, stats, loading, error, load };
}
