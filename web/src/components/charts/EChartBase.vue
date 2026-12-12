<script setup lang="ts">
import { computed, onActivated, onBeforeUnmount, onDeactivated, onMounted, ref, watch } from 'vue';
import { init, type ECharts } from 'echarts/core';
import type { EChartsCoreOption } from 'echarts/core';
import { useUIStore } from '@/stores/ui';
import './register';

const props = withDefaults(
  defineProps<{
    option: EChartsCoreOption;
    height?: string;
  }>(),
  { height: '320px' },
);

const ui = useUIStore();
const el = ref<HTMLDivElement | null>(null);
let chart: ECharts | null = null;
let observer: ResizeObserver | null = null;

const chartStyle = computed(() => ({ width: '100%', height: props.height }));

let active = true;

function update() {
  if (!active || !chart) return;
  const option = { ...props.option, animation: false, backgroundColor: 'transparent' };
  chart.setOption(option, { notMerge: true, lazyUpdate: true });
}

function render() {
  if (!el.value) return;
  chart?.dispose();
  chart = init(el.value, ui.isDark ? 'dark' : undefined);
  update();
}

onMounted(() => {
  render();
  if (el.value) {
    observer = new ResizeObserver(() => { if (active && el.value?.clientWidth) chart?.resize(); });
    observer.observe(el.value);
  }
});

watch(() => props.option, update);
onDeactivated(() => { active = false; });
onActivated(() => {
  active = true;
  chart?.resize();
  update();
});
watch(() => ui.resolvedTheme, render);

onBeforeUnmount(() => {
  observer?.disconnect();
  chart?.dispose();
});
</script>

<template>
  <div class="echart-frame">
    <div ref="el" class="echart-base" :style="chartStyle" />
  </div>
</template>
