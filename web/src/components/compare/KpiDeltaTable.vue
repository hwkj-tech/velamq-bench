<script setup lang="ts">
import { computed } from 'vue';
import { useI18n } from 'vue-i18n';
import { useCopy } from '@/composables/useCopy';
import { measureLabels, runProtocols } from '@/components/run/metrics';
import type { Run } from '@/api/types';
import { readThreshold } from './thresholds';

interface Row {
  run: Run;
  published: number;
  received: number;
  p95: number;
  p99: number;
  errorRate: number;
  publishRate: number;
}

type Key = keyof Omit<Row, 'run'>;
const props = defineProps<{ rows: Row[]; baselineId: string }>();
const { t } = useI18n();
const { tr } = useCopy();
const limits = {
  p95: readThreshold('p95'),
  p99: readThreshold('p99'),
  publishRate: readThreshold('rate'),
  errorRate: readThreshold('error'),
};
const baseline = computed(() => props.rows.find((row) => row.run.id === props.baselineId));
const columns = computed(() => {
  const labels = measureLabels(props.rows.flatMap((row) => row.run.workloads), tr);
  return [
    { key: 'published', label: labels.sent },
    { key: 'received', label: labels.received },
    { key: 'publishRate', label: tr('平均', 'Avg. ') + labels.publishRate },
    { key: 'p95', label: 'P95 (ms)' },
    { key: 'p99', label: 'P99 (ms)' },
    { key: 'errorRate', label: tr('平均错误/秒', 'Avg. errors/s') },
  ] as const;
});

function delta(value: number, key: Key): number | null {
  const reference = baseline.value?.[key];
  if (reference == null) return null;
  if (key === 'errorRate') return value - reference;
  if (!reference || (key === 'p95' || key === 'p99') && !value) return null;
  return ((value - reference) / reference) * 100;
}

function regressed(value: number, key: Key) {
  const diff = delta(value, key);
  if (diff === null || key === 'published' || key === 'received') return false;
  const worse = key === 'publishRate' ? -diff : diff;
  return worse > 0 && worse >= limits[key];
}

function formatDelta(value: number, key: Key) {
  const diff = delta(value, key);
  if (diff === null) return '—';
  const signed = diff.toLocaleString(undefined, { signDisplay: 'exceptZero', maximumFractionDigits: key === 'errorRate' ? 3 : 1 });
  return signed + (key === 'errorRate' ? '/s' : '%');
}
</script>

<template>
  <section class="panel">
    <div class="panel-head"><h2>{{ tr('指标对比', 'Metric comparison') }}</h2></div>
    <div class="delta-scroll">
      <table class="kpi-table">
        <thead>
          <tr>
            <th scope="col">{{ t('compare.table.run') }}</th>
            <th v-for="column in columns" :key="column.key" scope="col">{{ column.label }}</th>
          </tr>
        </thead>
        <tbody>
          <tr v-for="(row, index) in rows" :key="row.run.id" :class="{ baseline: baselineId === row.run.id }">
            <td>
              <RouterLink :to="`/runs/${row.run.id}`">{{ index + 1 }} · {{ row.run.name }}</RouterLink>
              <small>{{ runProtocols(row.run).join(' + ') }} · {{ new Date(row.run.started_at).toLocaleString() }}</small>
            </td>
            <td v-for="{key} in columns" :key="key">
              {{ (key === 'p95' || key === 'p99') && !row[key] ? '—' : row[key].toLocaleString(undefined, { maximumFractionDigits: 3 }) }}
              <small v-if="baselineId !== row.run.id" :class="{ regressed: regressed(row[key], key) }">
                {{ regressed(row[key], key) ? '⚠ ' : '' }}{{ formatDelta(row[key], key) }}
              </small>
            </td>
          </tr>
        </tbody>
      </table>
    </div>
    <p>{{ tr('变化量以所选基线为准，⚠ 表示达到偏好设置中的回归阈值。延迟分位数由报告估算，曲线展示各采样窗口的实测值。', 'Changes are relative to the baseline. ⚠ indicates a regression at or above your configured threshold. Charts show measured windows, while the table shows estimated report percentiles.') }}</p>
  </section>
</template>

<style scoped>
.delta-scroll { overflow-x: auto; }
.kpi-table { white-space: nowrap; }
.kpi-table th { font-weight: 550; }
.kpi-table a { display: block; font-weight: 600; white-space: normal; max-width: 260px; overflow-wrap: anywhere; }
.kpi-table a:hover { color: var(--accent-primary); }
.kpi-table small, p { display: block; color: var(--fg-muted); font-size: 12px; }
p { margin-top: 14px; }
.baseline { background: var(--accent-primary-soft); }
.kpi-table .regressed { color: var(--accent-danger); font-weight: 600; }
</style>
