<script setup lang="ts">
import { computed } from 'vue';
import type { EChartsCoreOption } from 'echarts/core';
import { useI18n } from 'vue-i18n';
import EChartBase from './EChartBase.vue';
import { chartDataZoom, chartGrid, chartLegend, chartTooltip, emptyChartGraphic, groupedSnapshots, hasVisibleSignal, lineSeriesBase, shortSeriesName, timeAxis, valueAxis, xOf } from './chart-utils';
import { useCopy } from '@/composables/useCopy';
import { measureLabels, workloadName } from '@/components/run/metrics';
import type { Annotation, MetricSnapshot, RunWorkload } from '@/api/types';

const props = withDefaults(
  defineProps<{
    snapshots: MetricSnapshot[];
    workloads: RunWorkload[];
    annotations?: Annotation[];
    aggregate?: boolean;
    height?: string;
  }>(),
  { annotations: () => [], aggregate: false, height: '320px' },
);
const chartHeight = computed(() => props.height ?? '320px');
const { t } = useI18n();
const { tr } = useCopy();

const option = computed<EChartsCoreOption>(() => {
  const labels = measureLabels(props.workloads, tr);
  const names = new Map(props.workloads.map((item, i) => [item.id, `${i + 1} · ${shortSeriesName(workloadName(item))}`]));
  const groups = props.aggregate ? {} : groupedSnapshots(props.snapshots);
  const values = props.snapshots.flatMap((snapshot) => [snapshot.publish_rate, snapshot.receive_rate]);
  const xs = props.snapshots.map(xOf);
  const pointCount = props.snapshots.length;
  const series = props.aggregate
    ? [
        {
          ...lineSeriesBase(0, pointCount),
          lineStyle: { width: 3.5, type: 'dashed' },
          name: labels.publishRate,
          type: 'line',
          data: props.snapshots.map((snapshot) => [xOf(snapshot), snapshot.publish_rate]),
        },
        {
          ...lineSeriesBase(1, pointCount),
          name: labels.receiveRate,
          type: 'line',
          data: props.snapshots.map((snapshot) => [xOf(snapshot), snapshot.receive_rate]),
        },
      ]
    : Object.entries(groups).flatMap(([id, points], groupIndex) => [
        {
          ...lineSeriesBase(groupIndex * 2, points.length),
          name: `${names.get(id) ?? shortSeriesName(id)} · ${labels.publishRate}`,
          type: 'line',
          data: points.map((snapshot) => [xOf(snapshot), snapshot.publish_rate]),
        },
        {
          ...lineSeriesBase(groupIndex * 2 + 1, points.length),
          name: `${names.get(id) ?? shortSeriesName(id)} · ${labels.receiveRate}`,
          type: 'line',
          data: points.map((snapshot) => [xOf(snapshot), snapshot.receive_rate]),
        },
      ]);
  return {
    animation: true,
    animationDuration: 700,
    animationDurationUpdate: 260,
    tooltip: chartTooltip(),
    legend: chartLegend(),
    grid: chartGrid(),
    xAxis: timeAxis(xs),
    yAxis: valueAxis(values, undefined, 100),
    dataZoom: chartDataZoom(),
    graphic: emptyChartGraphic(pointCount === 0 || !hasVisibleSignal(values), t('charts.emptyThroughput')),
    series,
  };
});
</script>

<template>
  <EChartBase :option="option" :height="chartHeight" />
</template>
