<script setup lang="ts">
import { computed } from 'vue';
import type { EChartsCoreOption } from 'echarts/core';
import EChartBase from './EChartBase.vue';
import { chartGrid, valueAxis, emptyChartGraphic, chartInk } from './chart-utils';
import { useCopy } from '@/composables/useCopy';
import type { MetricSnapshot } from '@/api/types';

const props = withDefaults(defineProps<{ snapshots: MetricSnapshot[]; height?: string }>(), { height: '300px' });
const { tr } = useCopy();

const option = computed<EChartsCoreOption>(() => {
  const counts = new Map<number, number>();
  for (const point of props.snapshots) {
    for (const bucket of point.latency_histogram ?? []) {
      counts.set(bucket.upper_bound_us, (counts.get(bucket.upper_bound_us) ?? 0) + bucket.count);
    }
  }
  const buckets = [...counts.entries()].sort(([a], [b]) => a - b);
  return {
    tooltip: { trigger: 'axis', confine: true, axisPointer: { type: 'shadow' } },
    graphic: emptyChartGraphic(!buckets.length, tr('本次运行暂无延迟直方图数据', 'No latency histogram available for this run')),
    grid: chartGrid(32, 28),
    xAxis: {
      type: 'category',
      data: buckets.map(([upper]) => `(${upper / 2000}, ${upper / 1000}] ms`),
      axisLabel: { color: chartInk(), hideOverlap: true },
      axisLine: { lineStyle: { color: 'rgba(128,140,166,.25)' } },
      axisTick: { show: false },
    },
    yAxis: { ...valueAxis(buckets.map(([, count]) => count), tr('样本数', 'Samples')), minInterval: 1 },
    series: [{
      name: tr('样本数', 'Samples'),
      type: 'bar',
      barMaxWidth: 46,
      itemStyle: { color: '#7468ed', borderRadius: [5, 5, 0, 0] },
      data: buckets.map(([, count]) => count),
    }],
  };
});
</script>

<template>
  <EChartBase :option="option" :height="props.height" />
</template>
