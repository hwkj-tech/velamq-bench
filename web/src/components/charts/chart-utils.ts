import type { Annotation, MetricSnapshot } from '@/api/types';

import { useUIStore } from '@/stores/ui';

export function chartInk() {
  return useUIStore().isDark ? '#b0bdd3' : '#63718a';
}

export const chartColors = ['#7061ea', '#12a38e', '#ee9148', '#4183ed', '#d65484', '#8899ad', '#ec5e58'];

export function xOf(snapshot: MetricSnapshot) {
  return snapshot.elapsed_ms / 1000;
}

export function chartGrid(top = 27, bottom = 51) {
  return { left: 10, right: 30, top, bottom, containLabel: true };
}

export function chartLegend() {
  return {
    type: 'scroll',
    bottom: 0,
    left: 'center',
    width: '80%',
    icon: 'circle',
    itemWidth: 8,
    itemHeight: 8,
    itemGap: 18,
    textStyle: { color: chartInk(), fontWeight: 500, fontSize: 12 },
    pageIconColor: '#7061ea',
    pageIconInactiveColor: '#355064',
    pageTextStyle: { color: chartInk() },
  };
}

export function chartTooltip() {
  return {
    trigger: 'axis',
    confine: true,
    formatter: formatTooltip,
    backgroundColor: 'rgba(28,34,54,.94)',
    borderColor: 'transparent',
    borderWidth: 1,
    textStyle: { color: '#e9f7ff' },
    axisPointer: { type: 'cross', lineStyle: { color: 'rgba(121,129,160,.65)', width: 1, type: 'dashed' } },
    extraCssText: 'box-shadow: 0 5px 20px rgba(25,30,60,.12); border-radius: 8px;',
  };
}

export function timeAxis(values: number[] = []) {
  const max = niceTimeMax(values);
  return {
    type: 'value',
    name: 's',
    nameLocation: 'end',
    nameGap: 10,
    min: 0,
    max,
    minInterval: max >= 5 ? 1 : undefined,
    splitNumber: max <= 10 ? 5 : 6,
    nameTextStyle: { color: chartInk(), fontWeight: 550 },
    axisLabel: { color: chartInk(), margin: 10, formatter: formatAxisNumber },
    axisLine: { lineStyle: { color: 'rgba(128,140,166,.25)' } },
    axisTick: { show: false },
    splitLine: { lineStyle: { color: 'rgba(128,140,166,.16)', type: 'dashed' } },
  };
}

export function valueAxis(values: number[], name?: string, zeroMax = 1) {
  const max = niceMax(values, zeroMax);
  return {
    type: 'value',
    name,
    min: 0,
    max,
    splitNumber: 4,
    nameTextStyle: { color: chartInk(), fontWeight: 550 },
    axisLabel: { color: chartInk(), margin: 8, formatter: formatAxisNumber },
    axisLine: { lineStyle: { color: 'rgba(128,140,166,.25)' } },
    axisTick: { show: false },
    splitLine: { lineStyle: { color: 'rgba(128,140,166,.16)', type: 'dashed' } },
  };
}

export function chartDataZoom() {
  return [];
}

export function lineSeriesBase(index: number, pointCount = 0) {
  const color = chartColors[index % chartColors.length];
  return {
    smooth: false,
    sampling: 'lttb',
    showSymbol: pointCount > 0 && pointCount <= 8,
    symbol: 'circle',
    symbolSize: 5,
    lineStyle: { width: 2.2, cap: 'round', join: 'round', color },
    itemStyle: { color, borderColor: '#ffffff', borderWidth: 1 },
    areaStyle: {
      opacity: 1,
      color: {
        type: 'linear',
        x: 0,
        y: 0,
        x2: 0,
        y2: 1,
        colorStops: [
          { offset: 0, color: `${color}21` },
          { offset: 1, color: `${color}00` },
        ],
      },
    },
    emphasis: { focus: 'series', scale: 1.3 },
    color,
  };
}

export function niceMax(values: number[], zeroMax = 1) {
  const raw = values.reduce((max, item) => Number.isFinite(item) ? Math.max(max, item) : max, 0);
  if (raw <= 0) return zeroMax;
  const pow = 10 ** Math.floor(Math.log10(raw));
  const scaled = raw / pow;
  const nice = scaled <= 1 ? 1 : scaled <= 2 ? 2 : scaled <= 5 ? 5 : 10;
  return nice * pow;
}

export function niceTimeMax(values: number[]) {
  const raw = values.reduce((max, item) => Number.isFinite(item) ? Math.max(max, item) : max, 0);
  if (raw <= 1) return 1;
  const unit = raw <= 10 ? 1 : raw <= 60 ? 5 : raw <= 600 ? 30 : 60;
  return Math.ceil(raw / unit) * unit;
}

export function hasVisibleSignal(values: number[]) {
  return values.some((value) => Number.isFinite(value) && Math.abs(value) > 0.000001);
}

export function emptyChartGraphic(show: boolean, text = '暂无指标数据') {
  if (!show) return undefined;
  return {
    type: 'text',
    left: 'center',
    top: 'middle',
    silent: true,
    style: {
      text,
      fill: chartInk(),
      fontSize: 14,
      fontWeight: 500,
    },
  };
}

function formatAxisNumber(value: number) {
  if (Math.abs(value) >= 1000) return `${Number((value / 1000).toFixed(2))}k`;
  if (Math.abs(value) >= 10 || Number.isInteger(value)) return String(Math.round(value));
  if (Math.abs(value) >= 1) return value.toFixed(1);
  return String(Number(value.toPrecision(3)));
}

function formatMetricNumber(value: unknown) {
  const numeric = Number(value);
  if (!Number.isFinite(numeric)) return String(value ?? '');
  if (Math.abs(numeric) >= 1000) return numeric.toLocaleString(undefined, { maximumFractionDigits: 0 });
  if (Math.abs(numeric) >= 100) return numeric.toFixed(1).replace(/\.0$/, '');
  if (Math.abs(numeric) >= 10) return numeric.toFixed(2).replace(/0+$/, '').replace(/\.$/, '');
  if (Math.abs(numeric) >= 1) return numeric.toFixed(2).replace(/0+$/, '').replace(/\.$/, '');
  return numeric.toFixed(3).replace(/0+$/, '').replace(/\.$/, '');
}

type TooltipParam = {
  axisValue?: unknown;
  marker?: string;
  name?: string;
  seriesName?: string;
  value?: unknown;
};

function formatTooltip(params: unknown) {
  const rows = (Array.isArray(params) ? params : [params]) as TooltipParam[];
  const axisValue = rows[0]?.axisValue ?? rows[0]?.name ?? '';
  const header = `${formatMetricNumber(axisValue)}s`;
  const body = rows
    .map((row) => {
      const value = Array.isArray(row.value) ? row.value[row.value.length - 1] : row.value;
      return `<div style="display:flex;align-items:center;gap:8px;min-width:190px;margin-top:6px;">${row.marker ?? ''}<span style="flex:1;">${escapeHtml(row.seriesName ?? '')}</span><strong style="font-variant-numeric:tabular-nums;">${formatMetricNumber(value)}</strong></div>`;
    })
    .join('');
  return `<div><div style="font-weight:700;margin-bottom:4px;">${escapeHtml(header)}</div>${body}</div>`;
}

function escapeHtml(value: string) {
  return value.replace(/[&<>"']/g, (char) => {
    if (char === '&') return '&amp;';
    if (char === '<') return '&lt;';
    if (char === '>') return '&gt;';
    if (char === '"') return '&quot;';
    return '&#39;';
  });
}

export function shortSeriesName(id: string) {
  if (id.length <= 18) return id;
  return `${id.slice(0, 4)}…${id.slice(-3)}`;
}

export function annotationMarkLines(annotations: Annotation[]) {
  return annotations.map((annotation) => ({
    xAxis: Math.max(0, (new Date(annotation.ts).getTime() - new Date(annotations[0]?.ts ?? annotation.ts).getTime()) / 1000),
    label: { formatter: annotation.title },
    lineStyle: { color: colorByCategory(annotation.category), type: 'dashed' },
  }));
}

export function colorByCategory(category: string) {
  if (category === 'sla_breach') return '#dc3f59';
  if (category === 'broker_event') return '#0891b2';
  if (category === 'config_change') return '#f59e0b';
  return '#64748b';
}

export function groupedSnapshots(snapshots: MetricSnapshot[]) {
  return snapshots.reduce<Record<string, MetricSnapshot[]>>((groups, snapshot) => {
    const key = snapshot.run_workload_id ?? 'aggregate';
    (groups[key] ??= []).push(snapshot);
    return groups;
  }, {});
}
