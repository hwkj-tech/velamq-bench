<script setup lang="ts">
import { useCopy } from '@/composables/useCopy';
import { ref } from 'vue';
import { useI18n } from 'vue-i18n';
import LatencyChart from '@/components/charts/LatencyChart.vue';
import LatencyHistogram from '@/components/charts/LatencyHistogram.vue';
import LatencyHeatmap from '@/components/charts/LatencyHeatmap.vue';
import type { Annotation, MetricSnapshot } from '@/api/types';

defineProps<{ multiple: boolean; snapshots: MetricSnapshot[]; annotations: Annotation[] }>();

const mode = ref<'lines' | 'histogram' | 'heatmap'>('lines');
const logScale = ref(false);
const { t } = useI18n();
const { tr } = useCopy();
</script>

<template>
  <section class="panel run-tab-panel">
    <div class="panel-head split">
      <h2>{{ t('runDetail.tabs.latency') }}</h2>
      <div class="segmented compact">
        <button :class="{ active: mode === 'lines' }" type="button" @click="mode = 'lines'">{{ t('runDetail.latency.lines') }}</button>
        <button :class="{ active: mode === 'histogram' }" type="button" @click="mode = 'histogram'">{{ t('runDetail.latency.histogram') }}</button>
        <button :class="{ active: mode === 'heatmap' }" type="button" @click="mode = 'heatmap'">{{ t('runDetail.latency.heatmap') }}</button>
        <button v-if="mode === 'lines'" :class="{ active: logScale }" type="button" @click="logScale = !logScale">{{ t('runDetail.latency.log') }}</button>
      </div>
    </div>
    <p v-if="mode === 'histogram'">{{ tr('按实际观测的延迟区间统计样本数，单位为毫秒。', 'Sample counts by observed latency interval in milliseconds.') }}</p>
    <p v-else-if="mode === 'heatmap'">{{ tr('展示最近 80 个有延迟数据的采样窗口。', 'Showing up to 80 recent windows with latency samples.') }}</p>
    <p v-if="multiple && mode !== 'histogram'">{{ tr('各分位数展示同一时间各负载采样值的峰值。', 'Percentile series show the highest value across workloads at each point.') }}</p>
    <LatencyChart v-if="mode === 'lines'" :snapshots="snapshots" :annotations="annotations" :log-scale="logScale" height="460px" />
    <LatencyHistogram v-else-if="mode === 'histogram'" :snapshots="snapshots" height="460px" />
    <LatencyHeatmap v-else :snapshots="snapshots" height="460px" />
  </section>
</template>
