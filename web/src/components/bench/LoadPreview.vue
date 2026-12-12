<script setup lang="ts">
import { computed, ref, useId } from 'vue';
import { useCopy } from '@/composables/useCopy';
import type { LoadShape } from '@/api/types';

const props = defineProps<{ shape: LoadShape; duration: number; multiplier: number; unit: string; connections: boolean }>();
const { tr } = useCopy();
const id = useId();
const cursor = ref<number | null>(null);
const seconds = computed(() => Math.max(1, props.duration || 1) / 1000);
const data = computed(() => {
  const s = props.shape;
  const duration = seconds.value;
  const points: [number,number][] = [];
  const add = (x: number, y: number) => points.push([x, Math.max(0, Number(y) || 0) * props.multiplier]);
  let total = 0;
  if (s.shape === 'ramp') {
    const end = Math.max(.001, s.duration_ms / 1000);
    add(0, s.from);
    add(Math.min(duration, end), end > duration ? Number(s.from) + (s.to - s.from) * duration / end : s.to);
    if (end < duration) add(duration, s.to);
  } else if (s.shape === 'step') {
    let elapsed = 0;
    for (const [i, stage] of s.stages.entries()) {
      add(elapsed, stage.rate);
      elapsed = i === s.stages.length - 1 ? duration : Math.min(duration, elapsed + stage.duration_ms / 1000);
      add(elapsed, stage.rate);
      if (elapsed >= duration) break;
    }
  } else if (s.shape === 'spike') {
    const period = Math.max(.001, s.period_ms / 1000);
    const peak = Math.min(period, s.peak_duration_ms / 1000);
    const high = Math.floor(duration / period) * peak + Math.min(peak, duration % period);
    total = (high * s.peak + (duration - high) * s.baseline) * props.multiplier;
    // Bound the SVG size even for a long test with sub-second spikes.
    const stride = Math.ceil(duration / period / 100);
    for (let x = 0; x < duration; x += period * stride) {
      add(x, s.peak);
      add(Math.min(x + peak, duration), s.peak);
      if (x + peak < duration) {
        add(x + peak, s.baseline);
        add(Math.min(x + period * stride, duration), s.baseline);
      }
    }
  } else {
    add(0, s.rate);
    if (s.shape === 'soak' && s.duration_ms < props.duration) {
      add(s.duration_ms / 1000, s.rate);
      add(s.duration_ms / 1000, 0);
      add(duration, 0);
    } else add(duration, s.rate);
  }
  if (s.shape !== 'spike') {
    for (const [i, [x,y]] of points.entries()) {
      const prev = points[i - 1];
      if (prev) total += (x - prev[0]) * (y + prev[1]) / 2;
    }
  }
  const max = Math.max(1, ...points.map(p => p[1]));
  const top = max <= 4 ? max : Math.ceil(max / 4) * 4;
  const xy = points.map(([x, y]) => [x / duration * 100, (1 - y / top) * 100]);
  return { xy, top, total: Math.round(total), points };
});
const hover = computed(() => {
  if (cursor.value == null) return null;
  const x = cursor.value * seconds.value;
  const next = data.value.points.findIndex(p => p[0] > x);
  const prev = next < 0 ? data.value.points.at(-1) : data.value.points[next - 1];
  const after = data.value.points[next];
  if (!prev) return null;
  const y = after ? prev[1] + (after[1] - prev[1]) * (x - prev[0]) / (after[0] - prev[0]) : prev[1];
  return { time: x.toFixed(1), y: Number(y.toFixed(2)), left: cursor.value * 100 + '%' };
});
function point(e: PointerEvent) {
  const rect = (e.currentTarget as HTMLElement).getBoundingClientRect();
  cursor.value = Math.max(0, Math.min(1, (e.clientX - rect.left) / rect.width));
}
const label = (n: number) => n >= 10000 ? (n / 1000).toFixed(1) + 'k' : Number(n.toFixed(2));
</script>

<template>
  <div class="preview">
    <div class="panel-heading">
      <strong>{{ tr('负载预览', 'Load preview') }} <small>({{ unit }})</small></strong>
      <span v-if="!connections">{{ tr('预计发送', 'Estimated sends') }} <b>{{ data.total.toLocaleString('en-US') }}</b> {{ tr('次', '') }}</span>
    </div>
    <div class="plot" @pointermove="point" @pointerleave="cursor = null">
      <div v-for="i in [0,1,2,3,4]" :key="i" class="grid-line" :style="{ bottom: i * 25 + '%' }"><span>{{ label(data.top * i / 4) }}</span></div>
      <svg viewBox="0 0 100 100" preserveAspectRatio="none" aria-hidden="true">
        <defs><linearGradient :id="id" x1="0" x2="0" y1="0" y2="1">
          <stop offset="0" stop-color="currentColor" stop-opacity=".26" />
          <stop offset="1" stop-color="currentColor" stop-opacity=".025" />
        </linearGradient></defs>
        <polygon :points="'0,100 ' + data.xy.join(' ') + ' 100,100'" :fill="'url(#' + id + ')'" />
        <polyline :points="data.xy.join(' ')" fill="none" stroke="currentColor" stroke-width="2.5" stroke-linejoin="round" vector-effect="non-scaling-stroke" />
      </svg>
      <template v-if="data.xy.length < 18">
        <i v-for="([x,y], index) in data.xy" :key="index" :style="{ left: x + '%', top: y + '%' }" />
      </template>
      <div class="times"><span v-for="i in [0,1,2,3,4,5,6]" :key="i">{{ label(i * seconds / 6) }}s</span></div>
      <div v-if="hover" class="guide" :style="{ left: hover.left }"><span :class="{ flip: (cursor || 0) > 0.5 }">{{ hover.time }}s · {{ hover.y }} {{ unit }}</span></div>
    </div>
  </div>
</template>

<style scoped>
.preview { padding-top: 17px; border-top: 1px solid var(--line-default); margin-top: auto; }
.panel-heading { font-size: 13px; }
.panel-heading > span, small { font-weight: 400; color: var(--fg-muted); }
small { font-size: 12px; margin-left: 3px; }
b { color: var(--accent-primary); margin-inline: 2px; }
.plot { position: relative; margin: 22px 14px 26px 36px; height: 118px; color: var(--accent-primary); cursor: crosshair; }
.plot svg, .grid-line, .times, .guide, i { position: absolute; pointer-events: none; }
.plot svg { width: 100%; height: 100%; overflow: visible; }
.grid-line, .times { width: 100%; font-size: 11px; color: var(--fg-soft); }
.grid-line { border-top: 1px dashed var(--line-default); }
.grid-line:first-child { border-top-style: solid; }
.grid-line span { position: absolute; right: calc(100% + 10px); transform: translateY(-55%); }
.times { top: calc(100% + 9px); display: flex; justify-content: space-between; }
.times span { width: 0; display: flex; justify-content: center; }
i { transform: translate(-50%, -50%); width: 8px; height: 8px; border-radius: 50%; border: 2px solid; background: var(--bg-surface); }
.guide { height: 100%; border-left: 1px dashed; }
.guide span { display: block; width: max-content; padding: 5px 8px; background: #252843; color: white; border-radius: 5px; margin: 8px; font-size: 12px; }
.flip { transform: translateX(calc(-100% - 16px)); }
</style>
