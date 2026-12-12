<script setup lang="ts">
import { computed } from 'vue';
import { useI18n } from 'vue-i18n';
import { Activity, AlertCircle, ArrowDownLeft, ArrowUpRight, Cable, Gauge, Layers, Timer } from 'lucide-vue-next';
import { useCopy } from '@/composables/useCopy';
import { formatLatency, measureLabels, peak, workloadConfig } from '@/components/run/metrics';
import ThroughputChart from '@/components/charts/ThroughputChart.vue';
import ConnectionsChart from '@/components/charts/ConnectionsChart.vue';
import LatencyChart from '@/components/charts/LatencyChart.vue';
import ErrorChart from '@/components/charts/ErrorChart.vue';
import WorkloadMiniCard from '@/components/run/WorkloadMiniCard.vue';
import type { Annotation, MetricSnapshot, Run, RunWorkload } from '@/api/types';
import type { ReportStats } from '@/composables/useCompareData';

const props = defineProps<{
  run: Run;
  snapshots: MetricSnapshot[];
  annotations: Annotation[];
  latest: MetricSnapshot | null;
  workloads: RunWorkload[];
  summary: ReportStats | null;
  snapshotsByWorkload: Record<string, MetricSnapshot[]>;
}>();
const { t } = useI18n();
const { tr } = useCopy();
const labels = computed(() => measureLabels(props.workloads, tr));
const onlyConnections = computed(() => props.workloads.every((w) => w.kind === 'conn'));
const mqtt = computed(() => props.workloads.every((w) => ['conn', 'pub', 'sub'].includes(w.kind)));
const maxClients = computed(() => props.summary?.max_connected ?? peak(props.snapshots, 'connected'));
const hasLatency = computed(() => !mqtt.value || Boolean(props.latest?.latency_count));
const errors = computed(() => props.summary?.total_errors ?? props.latest?.errors ?? 0);
const finished = computed(() => props.run.status !== 'running');
const frequency = computed(() => finished.value ? tr('平均', 'Avg. ') : tr('当前', 'Current '));
const rates = computed(() => {
  const summary = props.summary;
  if (summary) return [summary.avg_publish_rate, summary.avg_receive_rate, summary.avg_error_rate] as const;
  const { publish_rate, receive_rate, error_rate, published, received, errors, elapsed_ms } = props.latest ?? {};
  const seconds = ((elapsed_ms ?? 0) - (props.snapshots[0]?.elapsed_ms ?? 0)) / 1000;
  return finished.value && seconds > 0
    ? [(published ?? 0) / seconds, (received ?? 0) / seconds, (errors ?? 0) / seconds] as const
    : [publish_rate ?? 0, receive_rate ?? 0, error_rate ?? 0] as const;
});
const p95 = computed(() => props.summary?.latency_p95_ms ?? peak(props.snapshots, 'latency_p95_ms'));
const p99 = computed(() => props.summary?.latency_p99_ms ?? peak(props.snapshots, 'latency_p99_ms'));
const maxRate = computed(() => props.snapshots.reduce((max, sample) => Math.max(max, sample.connect_rate), 0));
</script>

<template>
  <section class="run-tab-grid">
    <div class="kpi-strip">
      <template v-if="onlyConnections">
        <article class="kpi-card">
          <span><Cable :size="17" />{{ tr('峰值连接', 'Peak connections') }}</span>
          <strong>{{ maxClients.toLocaleString() }}</strong>
          <small>{{ labels.connected }} · {{ latest?.connected ?? 0 }}</small>
        </article>
        <article class="kpi-card">
          <span><Gauge :size="17" />{{ tr('峰值连接速率', 'Peak connection rate') }}</span>
          <strong>{{ maxRate.toFixed(1) }}/s</strong>
          <small>{{ labels.connectRate }} · {{ latest?.connect_rate.toFixed(1) ?? 0 }}</small>
        </article>
      </template>
      <template v-else>
        <article class="kpi-card">
          <span><ArrowUpRight :size="17" />{{ labels.sent }}</span>
          <strong>{{ (summary?.total_published ?? latest?.published ?? 0).toLocaleString() }}</strong>
          <small>{{ frequency }}{{ labels.publishRate }} · {{ rates[0].toFixed(1) }}</small>
        </article>
        <article class="kpi-card received">
          <span><ArrowDownLeft :size="17" />{{ labels.received }}</span>
          <strong>{{ (summary?.total_received ?? latest?.received ?? 0).toLocaleString() }}</strong>
          <small>{{ frequency }}{{ labels.receiveRate }} · {{ rates[1].toFixed(1) }}</small>
        </article>
      </template>
      <article v-if="hasLatency" class="kpi-card">
        <span><Timer :size="17" />{{ summary ? tr('P95 延迟估算', 'Estimated P95') : tr('采样 P95 峰值', 'Peak window P95') }}</span>
        <strong>{{ formatLatency(p95) }}</strong>
        <small>P99 · {{ formatLatency(p99) }}</small>
      </article>
      <article v-else class="kpi-card">
        <span><Cable :size="17" />{{ onlyConnections ? tr('目标客户端', 'Target clients') : tr('峰值连接', 'Peak connections') }}</span>
        <strong>{{ onlyConnections ? workloads.reduce((sum,w) => sum + (workloadConfig(w).clients ?? 0), 0).toLocaleString() : maxClients.toLocaleString() }}</strong>
        <small>{{ labels.connected }} · {{ latest?.connected ?? 0 }}</small>
      </article>
      <article class="kpi-card errors">
        <span><AlertCircle :size="17" />{{ tr('错误总数', 'Total errors') }}</span>
        <strong :class="{ 'error-text': errors > 0 }">{{ errors.toLocaleString() }}</strong>
        <small>{{ frequency }}{{ tr('错误/秒', 'errors/s') }} · {{ rates[2].toFixed(2) }}</small>
      </article>
    </div>
    <div class="overview-charts">
      <section class="panel">
        <div class="panel-heading">
          <h2><Activity :size="18" />{{ onlyConnections ? t('runDetail.tabs.connections') : tr('吞吐趋势', 'Throughput') }}</h2>
        </div>
        <ConnectionsChart v-if="onlyConnections" :snapshots="snapshots" :workloads="workloads" height="260px" />
        <ThroughputChart v-else :workloads="workloads" :snapshots="snapshots" :annotations="annotations" aggregate height="260px" />
      </section>
      <section class="panel">
        <template v-if="hasLatency">
          <div class="panel-heading">
            <h2><Timer :size="18" />{{ tr('延迟分位数', 'Latency percentiles') }}</h2>
            <small v-if="workloads.length > 1">{{ tr('各负载采样峰值', 'Peak across workloads') }}</small>
          </div>
          <LatencyChart :snapshots="snapshots" :annotations="annotations" compact height="260px" />
        </template>
        <template v-else-if="onlyConnections">
          <div class="panel-heading"><h2><AlertCircle :size="18" />{{ t('runDetail.errorTrend') }}</h2></div>
          <ErrorChart :snapshots="snapshots" height="260px" />
        </template>
        <template v-else>
          <div class="panel-heading"><h2><Cable :size="18" />{{ t('runDetail.tabs.connections') }}</h2></div>
          <ConnectionsChart :snapshots="snapshots" :workloads="workloads" height="260px" />
        </template>
      </section>
    </div>
    <section class="panel">
      <div class="panel-heading"><h2><Layers :size="18" />{{ tr('负载明细', 'Workloads') }}</h2></div>
      <div class="workload-mini-grid">
        <WorkloadMiniCard
          v-for="workload in workloads"
          :key="workload.id"
          :workload="workload"
          :samples="snapshotsByWorkload[workload.id] ?? []"
          :finished="finished"
        />
      </div>
    </section>
  </section>
</template>

<style scoped>
.kpi-card span { display: flex; align-items: center; gap: 6px; font-size: 13px; }
.kpi-card strong { font-size: clamp(20px,2vw,28px); letter-spacing: -.025em; overflow-wrap: anywhere; }
.kpi-card.received svg { color: var(--accent-secondary); }
.kpi-card.errors svg { color: var(--accent-danger); }
small { color: var(--fg-muted); font-size: 12px; }
.overview-charts { display: grid; grid-template-columns: repeat(2,minmax(0,1fr)); gap: 14px; }
.panel-heading { margin-bottom: 16px; flex-wrap: wrap; }
.workload-mini-grid { display: grid; grid-template-columns: minmax(0,1fr); gap: 0; }
@media (max-width: 850px) {
  .overview-charts { grid-template-columns: minmax(0,1fr); }
  .kpi-strip { grid-template-columns: repeat(2,minmax(0,1fr)); }
  .kpi-card { padding: 14px; }
}
</style>
