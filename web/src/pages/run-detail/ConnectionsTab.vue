<script setup lang="ts">
import ConnectionsChart from '@/components/charts/ConnectionsChart.vue';
import { computed } from 'vue';
import { useCopy } from '@/composables/useCopy';
import { measureLabels, peak } from '@/components/run/metrics';
import type { MetricSnapshot, RunWorkload } from '@/api/types';

const props = defineProps<{ workloads: RunWorkload[]; snapshots: MetricSnapshot[]; latest: MetricSnapshot | null }>();
const { tr } = useCopy();
const labels = computed(() => measureLabels(props.workloads, tr));
</script>

<template>
  <section class="run-tab-grid">
    <div class="kpi-strip">
      <article class="kpi-card">
        <span>{{ labels.connected }}</span>
        <strong>{{ latest?.connected ?? 0 }}</strong>
      </article>
      <article class="kpi-card">
        <span>{{ labels.connectRate }}</span>
        <strong>{{ (latest?.connect_rate ?? 0).toFixed(1) }}</strong>
      </article>
      <article class="kpi-card">
        <span>{{ tr('峰值客户端', 'Peak clients') }}</span>
        <strong>{{ peak(snapshots, 'connected') }}</strong>
      </article>
    </div>
    <section class="panel">
      <div class="panel-head"><h2>{{ labels.connected }}</h2></div>
      <ConnectionsChart :workloads="workloads" :snapshots="snapshots" height="420px" />
    </section>
  </section>
</template>
