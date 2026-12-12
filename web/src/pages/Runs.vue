<script setup lang="ts">
import { computed, onMounted, ref, watch } from 'vue';
import { RouterLink, useRoute, useRouter } from 'vue-router';
import { ChevronLeft, ChevronRight, GitCompare, RefreshCw, Search, Trash2, X } from 'lucide-vue-next';
import { useI18n } from 'vue-i18n';
import { useRunsStore } from '@/stores/runs';
import { useCopy } from '@/composables/useCopy';
import { useToast } from '@/composables/useToast';
import { useCompareData } from '@/composables/useCompareData';
import { durationLabel, measureLabels, runProtocols } from '@/components/run/metrics';
import KpiDeltaTable from '@/components/compare/KpiDeltaTable.vue';
import OverlayChart from '@/components/compare/OverlayChart.vue';
import AppEmpty from '@/components/feedback/AppEmpty.vue';
import AppError from '@/components/feedback/AppError.vue';
import AppLoading from '@/components/feedback/AppLoading.vue';

const runs = useRunsStore();
const route = useRoute();
const router = useRouter();
const { t } = useI18n();
const { tr } = useCopy();
const toast = useToast();
const compare = useCompareData();
const compareMode = ref(Boolean(route.query.ids));
const selectedIds = ref([...new Set(String(route.query.ids ?? '').split(',').filter((id) => /^[\w-]+$/.test(id)))].slice(0, 4));
const baselineId = ref(selectedIds.value[0] ?? '');
const labels = computed(() => measureLabels(compare.items.value.flatMap(({ run }) => run.workloads), tr));
const query = ref('');
const protocolFilter = ref('');
const statusFilter = ref('');
const page = ref(1);
const pageSize = 10;

const filtered = computed(() => runs.list.filter((run) => {
  if (statusFilter.value && statusFilter.value !== run.status) return false;
  if (protocolFilter.value && !runProtocols(run).some((name) => name === protocolFilter.value)) return false;
  return [run.name, run.id, run.description, ...run.tags].join(' ').toLowerCase().includes(query.value.trim().toLowerCase());
}));
const pages = computed(() => Math.max(1, Math.ceil(filtered.value.length / pageSize)));
const visible = computed(() => filtered.value.slice((page.value - 1) * pageSize, page.value * pageSize));

watch([query, statusFilter, protocolFilter], () => { page.value = 1; });
watch(pages, (total) => { page.value = Math.min(total, page.value); });

async function refresh() {
  await Promise.all([runs.load(500), compare.load(selectedIds.value)]);
}
onMounted(refresh);

watch(selectedIds, (ids) => {
  baselineId.value = ids.includes(baselineId.value) ? baselineId.value : (ids[0] ?? '');
  void router.replace({ path: '/runs', query: ids.length ? { ids: ids.join(',') } : {} });
  void compare.load(ids);
});

function toggleCompareMode() {
  compareMode.value = !compareMode.value;
  if (!compareMode.value) selectedIds.value = [];
}

function toggleRunSelection(id: string) {
  selectedIds.value = selectedIds.value.includes(id)
    ? selectedIds.value.filter((item) => item !== id)
    : [...selectedIds.value, id].slice(0, 4);
}

async function removeRun(id: string, name: string) {
  if (!window.confirm(t('runs.confirmDelete', { name }))) return;
  try {
    await runs.remove(id);
    selectedIds.value = selectedIds.value.filter((item) => item !== id);
    toast.success(t('runs.deleted'));
  } catch (err) {
    toast.error(err instanceof Error ? err.message : String(err));
  }
}
</script>

<template>
  <section class="page-stack">
    <div class="page-title">
      <div>
        <h1>{{ t('runs.title') }}</h1>
        <p>{{ compareMode ? t('compare.subtitle') : tr('按协议和状态查找压测结果，查看报告或对比多次运行。', 'Filter by protocol and status, review reports or compare runs.') }}</p>
      </div>
      <div class="page-title-actions">
        <button class="secondary-action" type="button" :disabled="runs.loading" @click="refresh">
          <RefreshCw :size="16" />{{ t('common.refresh') }}
        </button>
        <button :class="compareMode ? 'secondary-action' : 'primary-action'" type="button" @click="toggleCompareMode">
          <component :is="compareMode ? X : GitCompare" :size="16" />
          {{ compareMode ? t('runs.exitCompare') : t('runs.compareAction') }}
        </button>
      </div>
    </div>
    <AppError :message="runs.error || ''" />
    <section class="panel history">
      <div class="filters">
        <label class="search">
          <Search :size="16" />
          <input v-model="query" type="search" class="control" :aria-label="tr('搜索运行', 'Search runs')" :placeholder="tr('搜索名称、标签或 ID', 'Search by name, tag or ID')" />
        </label>
        <select v-model="protocolFilter" class="control compact" :aria-label="tr('协议', 'Protocol')">
          <option value="">{{ tr('全部协议', 'All protocols') }}</option>
          <option v-for="name in ['HTTP', 'MQTT', 'WebSocket']" :key="name">{{ name }}</option>
        </select>
        <select v-model="statusFilter" class="control compact" :aria-label="t('runs.table.status')">
          <option value="">{{ tr('全部状态', 'All statuses') }}</option>
          <option v-for="status in ['running','completed','stopped','failed','pending']" :key="status" :value="status">{{ t(`status.${status}`) }}</option>
        </select>
        <span v-if="compareMode" class="selected-count">{{ tr('已选', 'Selected') }} {{ selectedIds.length }} / 4</span>
      </div>
      <div class="table-viewport">
        <table class="history-table">
          <thead>
            <tr>
              <th v-if="compareMode" scope="col">{{ tr('选择', 'Select') }}</th>
              <th scope="col">{{ t('runs.table.name') }}</th>
              <th scope="col">{{ tr('协议', 'Protocol') }}</th>
              <th scope="col">{{ t('runs.table.status') }}</th>
              <th scope="col">{{ tr('负载数', 'Workloads') }}</th>
              <th scope="col">{{ tr('时长', 'Duration') }}</th>
              <th scope="col">{{ t('runs.table.startedAt') }}</th>
              <th scope="col">{{ t('runs.table.actions') }}</th>
            </tr>
          </thead>
          <tbody>
            <tr v-for="run in visible" :key="run.id" :class="{ chosen: selectedIds.includes(run.id) }">
              <td v-if="compareMode">
                <input
                  type="checkbox"
                  :aria-label="t('runs.selectForCompare', { name: run.name })"
                  :checked="selectedIds.includes(run.id)"
                  :disabled="!selectedIds.includes(run.id) && selectedIds.length >= 4"
                  @change="toggleRunSelection(run.id)"
                />
              </td>
              <td>
                <RouterLink class="run-link" :to="`/runs/${run.id}`">{{ run.name || run.id }}</RouterLink>
              </td>
              <td>
                <div class="protocols">
                  <span v-for="name in runProtocols(run)" :key="name" :data-protocol="name">{{ name }}</span>
                </div>
              </td>
              <td><span class="status-chip" :data-status="run.status">{{ t(`status.${run.status}`) }}</span></td>
              <td>{{ run.workloads.length }}</td>
              <td>{{ run.stopped_at ? durationLabel(Date.parse(run.stopped_at) - Date.parse(run.started_at)) : '—' }}</td>
              <td>{{ new Date(run.started_at).toLocaleString() }}</td>
              <td>
                <div class="actions">
                  <RouterLink class="text-action" :to="`/runs/${run.id}`">{{ tr('详情', 'Details') }}</RouterLink>
                  <button class="bare" type="button" :aria-label="t('common.delete') + ' ' + run.name" :title="t('common.delete')" :disabled="run.status === 'running'" @click="removeRun(run.id, run.name)">
                    <Trash2 :size="15" />
                  </button>
                </div>
              </td>
            </tr>
          </tbody>
        </table>
      </div>
      <AppLoading v-if="runs.loading" :label="tr('正在加载运行记录…', 'Loading runs…')" compact />
      <AppEmpty v-else-if="!visible.length" :title="runs.list.length ? tr('没有匹配的运行记录', 'No matching runs') : t('runs.empty')" />
      <footer v-if="visible.length">
        <span>{{ tr(`共 ${filtered.length} 条`, `${filtered.length} runs`) }}</span>
        <div v-if="pages > 1">
          <button class="icon-button" type="button" :aria-label="tr('上一页', 'Previous page')" :disabled="page <= 1" @click="page--"><ChevronLeft :size="16" /></button>
          {{ page }} / {{ pages }}
          <button class="icon-button" type="button" :aria-label="tr('下一页', 'Next page')" :disabled="page >= pages" @click="page++"><ChevronRight :size="16" /></button>
        </div>
      </footer>
    </section>

    <template v-if="compareMode">
      <AppError :message="compare.error.value" />
      <AppLoading v-if="compare.loading.value" :label="tr('正在读取报告…', 'Loading reports…')" compact />
      <div v-else-if="compare.items.value.length" class="comparison">
        <button v-for="({ run }, i) in compare.items.value" :key="run.id" class="secondary-action" type="button" @click="toggleRunSelection(run.id)">
          {{ i + 1 }} · {{ run.name }} <X :size="14" />
        </button>
        <label>
          {{ t('runDetail.baseline') }}
          <select v-model="baselineId" class="control compact">
            <option v-for="({ run }, i) in compare.items.value" :key="run.id" :value="run.id">{{ i + 1 }} · {{ run.name }}</option>
          </select>
        </label>
      </div>
      <AppEmpty v-if="selectedIds.length < 2" :title="t('compare.empty')" compact />
      <template v-else-if="compare.items.value.length >= 2">
        <KpiDeltaTable :rows="compare.stats.value" :baseline-id="baselineId" />
        <div class="compare-chart-grid">
          <OverlayChart :title="labels.publishRate" metric="publish_rate" :items="compare.items.value" />
          <OverlayChart :title="labels.receiveRate" metric="receive_rate" :items="compare.items.value" />
          <OverlayChart :title="t('compare.charts.p95') + ' (ms)'" metric="latency_p95_ms" :items="compare.items.value" />
          <OverlayChart :title="t('compare.charts.p99') + ' (ms)'" metric="latency_p99_ms" :items="compare.items.value" />
          <OverlayChart :title="labels.connected" metric="connected" :items="compare.items.value" />
          <OverlayChart :title="t('compare.table.errorRate')" metric="error_rate" :items="compare.items.value" />
        </div>
      </template>
    </template>
  </section>
</template>

<style scoped>
.history { padding: 0; }
.filters, .actions, footer, footer div, .protocols, .comparison, .comparison label { display: flex; gap: 10px; align-items: center; }
.filters, .comparison { flex-wrap: wrap; }
.filters { padding: 18px 20px; }
.search { width: min(100%,320px); position: relative; }
.search input { padding-left: 36px; }
.search svg { position: absolute; left: 12px; top: 12px; color: var(--fg-soft); }
.selected-count, .comparison label { margin-left: auto; color: var(--accent-primary); font-weight: 600; }
.comparison label select { max-width: 210px; }
.comparison button { white-space: normal; overflow-wrap: anywhere; max-width: 100%; }
.table-viewport { overflow-x: auto; }
.history-table { border-collapse: collapse; width: 100%; white-space: nowrap; font-size: 13px; color: var(--fg-muted); }
.history-table th, .history-table td { border-block: 1px solid var(--line-default); padding: 12px 18px; text-align: left; }
.history-table th { font-weight: 550; background: var(--bg-inset); }
.history-table th:last-child { text-align: right; }
.history-table tr:hover { background: var(--bg-inset); }
.history-table tr.chosen { background: var(--accent-primary-soft); }
.run-link { display: block; color: var(--fg-default); max-width: min(32vw,320px); font-weight: 600; font-size: 14px; white-space: normal; overflow-wrap: anywhere; }
.run-link:hover { color: var(--accent-primary); }
.actions { justify-content: flex-end; }
.actions button:hover { color: var(--accent-danger); }
.protocols { gap: 5px; flex-wrap: wrap; }
.protocols span { color: var(--accent-primary); font-size: 12px; font-weight: 650; }
.protocols [data-protocol='MQTT'] { color: var(--accent-secondary); }
.protocols [data-protocol='WebSocket'] { color: var(--accent-warning); }
footer { justify-content: space-between; padding: 14px 20px; color: var(--fg-muted); font-size: 13px; }
@media (max-width: 720px) {
  .filters { padding: 12px; }
  .search { width: 100%; }
  .history-table th, .history-table td { padding: 10px 12px; }
  .run-link { min-width: 120px; }
  .compare-chart-grid { grid-template-columns: minmax(0,1fr); }
  .selected-count, .comparison label { margin-left: 0; }
}
</style>
