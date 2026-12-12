<script setup lang="ts">
import { computed } from 'vue';
import type { EChartsCoreOption } from 'echarts/core';
import { useI18n } from 'vue-i18n';
import EChartBase from './EChartBase.vue';
import { emptyChartGraphic, chartInk } from './chart-utils';
import type { MetricSnapshot } from '@/api/types';

const props = withDefaults(defineProps<{ snapshots: MetricSnapshot[]; height?: string }>(), { height: '300px' });
const { t } = useI18n();

const option = computed<EChartsCoreOption>(() => {
  const points = props.snapshots.filter((sample) => sample.latency_max_ms > 0).slice(-80);
  const buckets = ['P50', 'P90', 'P95', 'P99', 'Max'];
  const values = points.flatMap((snapshot, x) => [
    [x, 0, snapshot.latency_p50_ms],
    [x, 1, snapshot.latency_p90_ms],
    [x, 2, snapshot.latency_p95_ms],
    [x, 3, snapshot.latency_p99_ms],
    [x, 4, snapshot.latency_max_ms],
  ]);
  return {
    graphic: emptyChartGraphic(!points.length, t('charts.emptyLatency')),
    tooltip: {
      trigger: 'item',
      confine: true,
      formatter({ value: [x, y, ms] }: { value: [number, number, number] }) {
        return `${points[x]!.elapsed_ms / 1000}s · ${buckets[y]} · ${ms} ms`;
      },
    },
    grid: { left: 16, right: 25, top: 14, bottom: 76, containLabel: true },
    xAxis: { type: 'category', data: points.map((s) => `${s.elapsed_ms / 1000}s`), axisLabel: { color: chartInk() } },
    yAxis: { type: 'category', data: buckets, axisLabel: { color: chartInk() } },
    visualMap: {
      show: points.length > 0,
      min: 0,
      max: Math.max(...points.map((s) => s.latency_max_ms), 0.001),
      precision: 3,
      calculable: true,
      orient: 'horizontal',
      left: 'center',
      bottom: 8,
      itemHeight: 116,
      textStyle: { color: chartInk() },
      inRange: { color: ['#eceaff', '#c0b8fb', '#786ae8', '#5142b0', '#332b75'] },
    },
    series: [{ name: 'ms', type: 'heatmap', data: values, itemStyle: { borderColor: 'rgba(255,255,255,.45)', borderWidth: 1 } }],
  };
});
</script>

<template>
  <EChartBase :option="option" :height="props.height" />
</template>
