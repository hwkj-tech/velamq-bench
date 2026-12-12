<script setup lang="ts">
import { computed } from 'vue';
import { useCopy } from '@/composables/useCopy';
import { formatLatency, measureLabels, peak, protocol, workloadConfig } from './metrics';
import type { MetricSnapshot, RunWorkload } from '@/api/types';

const props = defineProps<{ workload: RunWorkload; samples: MetricSnapshot[]; finished: boolean }>();
const { tr } = useCopy();
const config = computed(() => workloadConfig(props.workload));
const latest = computed(() => props.samples.at(-1));
const labels = computed(() => measureLabels([props.workload], tr));
const target = computed(() => {
  const { request, topics, qos, broker_endpoint: broker } = config.value;
  if (request) {
    try {
      const url = new URL(request.url);
      return [props.workload.kind === 'http' ? request.method : '', url.origin + url.pathname].join(' ').trim();
    } catch {
      return request.method;
    }
  }
  const endpoint = broker ? broker.protocol + '://' + broker.host + ':' + broker.port + ' · ' : '';
  return endpoint + (props.workload.kind === 'conn'
    ? tr('连接测试', 'Connection test')
    : [props.workload.kind.toUpperCase(), topics?.topic_template, qos?.toUpperCase()].join(' · '));
});
</script>

<template>
  <article class="workload-line">
    <div class="workload-name">
      <strong>{{ protocol(workload.kind) }} · {{ config.name || workload.workload_id }}</strong>
      <span :title="target">{{ target }}</span>
    </div>
    <div>
      <span>{{ finished ? tr('峰值客户端', 'Peak clients') : labels.connected }}</span>
      <strong>{{ finished ? peak(samples, 'connected') : latest?.connected ?? '—' }}</strong>
    </div>
    <div>
      <span>{{ labels.sent }}</span>
      <strong>{{ latest?.published.toLocaleString() ?? '—' }}</strong>
    </div>
    <div>
      <span>{{ labels.received }}</span>
      <strong>{{ latest?.received.toLocaleString() ?? '—' }}</strong>
    </div>
    <div>
      <span>{{ tr('采样 P95 峰值', 'Peak window P95') }}</span>
      <strong>{{ formatLatency(peak(samples, 'latency_p95_ms')) }}</strong>
    </div>
    <div>
      <span>{{ tr('错误数', 'Errors') }}</span>
      <strong :class="{ 'error-text': latest?.errors }">{{ latest?.errors.toLocaleString() ?? '—' }}</strong>
    </div>
  </article>
</template>

<style scoped>
.workload-line { display: grid; grid-template-columns: minmax(0,2.2fr) repeat(4,minmax(0,1fr)) minmax(0,.7fr); gap: 16px; align-items: center; }
.workload-line + .workload-line { border-top: 1px solid var(--line-default); padding-top: 16px; margin-top: 16px; }
.workload-line div { display: grid; gap: 4px; overflow-wrap: anywhere; }
.workload-line span { color: var(--fg-muted); font-size: 12px; }
.workload-name { grid-template-columns: minmax(0,1fr); }
.workload-name span { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
@media (max-width: 790px) {
  .workload-line { grid-template-columns: repeat(3,minmax(0,1fr)); }
  .workload-name { grid-column: 1 / -1; }
}
</style>
