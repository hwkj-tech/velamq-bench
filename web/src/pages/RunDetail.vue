<script setup lang="ts">
import { computed, onMounted } from 'vue';
import { useRouter } from 'vue-router';
import { useI18n } from 'vue-i18n';
import RunHero from '@/components/run/RunHero.vue';
import { api } from '@/api/client';
import { useRunDetail } from '@/composables/useRunDetail';
import OverviewTab from '@/pages/run-detail/OverviewTab.vue';
import LatencyTab from '@/pages/run-detail/LatencyTab.vue';
import ThroughputTab from '@/pages/run-detail/ThroughputTab.vue';
import ConnectionsTab from '@/pages/run-detail/ConnectionsTab.vue';
import ErrorsTab from '@/pages/run-detail/ErrorsTab.vue';
import LogsTab from '@/pages/run-detail/LogsTab.vue';
import ConfigTab from '@/pages/run-detail/ConfigTab.vue';
import NotesTab from '@/pages/run-detail/NotesTab.vue';
import AppError from '@/components/feedback/AppError.vue';
import AppLoading from '@/components/feedback/AppLoading.vue';
import { useCopy } from '@/composables/useCopy';
import { protocol, workloadName } from '@/components/run/metrics';
import { useToast } from '@/composables/useToast';

const props = defineProps<{ id: string; tab?: string }>();
const router = useRouter();
const { t, locale } = useI18n();
const toast = useToast();
const { tr } = useCopy();
const detail = useRunDetail(props.id);

const tabs = [
  'overview',
  'latency',
  'throughput',
  'connections',
  'errors',
  'logs',
  'config',
  'notes',
] as const;

type RunTab = (typeof tabs)[number];

const activeTab = computed<RunTab>(() => (tabs.includes(props.tab as RunTab) ? (props.tab as RunTab) : 'overview'));
const durationMs = computed(() => detail.summary.value?.duration_ms || detail.aggregate.value.at(-1)?.elapsed_ms || 0);
const filterable = computed(() => ['overview', 'latency', 'throughput', 'connections', 'errors'].includes(activeTab.value));
const canMarkBaseline = computed(() => {
  const run = detail.run.value;
  return Boolean(run?.scenario_id && (run.status === 'completed' || run.status === 'stopped'));
});

onMounted(detail.load);

function selectTab(tab: RunTab) {
  router.push(`/runs/${props.id}/${tab}`);
}

function openNotes() {
  selectTab('notes');
}

async function markBaseline() {
  const run = detail.run.value;
  if (!run?.scenario_id) return;
  try {
    const result = await api.setScenarioBaseline(run.scenario_id, run.baseline_of_scenario_id ? null : run.id);
    detail.run.value = { ...run, baseline_of_scenario_id: result.baseline_run_id ? run.scenario_id : null };
    toast.success(tr('基线已更新', 'Baseline updated'));
  } catch (err) {
    toast.error(String(err));
  }
}

async function exportChart(format: 'svg' | 'pdf' | 'csv' | 'zip') {
  const run = detail.run.value;
  if (!run) return;
  if (format === 'zip' && !window.confirm(tr(
    'ZIP 数据包包含运行配置、请求内容和关联资源，可能含有凭据。确定导出到本机吗？',
    'The ZIP includes run configuration, request data and related resources that may contain credentials. Export locally?',
  ))) return;
  try {
    const download = {
      pdf: () => api.exportRunPdf(run.id, locale.value),
      csv: () => api.exportRunCsv(run.id),
      svg: () => api.exportRunChart(run.id, locale.value),
      zip: () => api.exportBundle([run.id]),
    };
    const blob = await download[format]();
    const url = URL.createObjectURL(blob);
    const anchor = document.createElement('a');
    anchor.href = url;
    anchor.download = `velamq-report-${run.id}.${format}`;
    anchor.click();
    URL.revokeObjectURL(url);
    toast.success(t('runDetail.exported'));
  } catch (err) {
    toast.error(err instanceof Error ? err.message : String(err));
  }
}
</script>

<template>
  <section class="page-stack run-detail">
    <RunHero
      v-if="detail.run.value"
      :run="detail.run.value"
      :status="detail.status.value"
      :duration-ms="durationMs"
      :can-mark-baseline="canMarkBaseline"
      :is-baseline="Boolean(detail.run.value?.baseline_of_scenario_id)"
      @stop="detail.stop"
      @add-annotation="openNotes"
      @mark-baseline="markBaseline"
      @export-chart="exportChart"
    />

    <div class="run-tools">
      <nav class="run-tabs" :aria-label="t('runDetail.tabsLabel')">
        <button
          v-for="tabName in tabs"
          :key="tabName"
          type="button"
          :aria-current="activeTab === tabName ? 'page' : undefined"
          @click="selectTab(tabName)"
        >
          {{ tabName === 'connections' && detail.workloads.value.every((item) => item.kind === 'http')
            ? tr('并发', 'Clients') : t(`runDetail.tabs.${tabName}`) }}
        </button>
      </nav>
      <select
        v-if="filterable && (detail.run.value?.workloads.length ?? 0) > 1"
        v-model="detail.selected.value"
        class="control compact"
        :aria-label="tr('筛选负载', 'Filter workloads')"
      >
        <option value="">{{ tr('全部负载', 'All workloads') }}</option>
        <option v-for="item in detail.run.value?.workloads" :key="item.id" :value="item.id">
          {{ protocol(item.kind) }} · {{ workloadName(item) }}
        </option>
      </select>
    </div>

    <AppError :message="detail.error.value" />
    <AppLoading v-if="detail.loading.value" :label="t('runDetail.loading')" compact />

    <KeepAlive v-if="detail.run.value">
      <OverviewTab
        v-if="activeTab === 'overview'"
        :run="detail.run.value"
        :snapshots="detail.snapshots.value"
        :annotations="detail.annotations.value"
        :latest="detail.latest.value"
        :workloads="detail.workloads.value"
        :summary="detail.selected.value ? null : detail.summary.value"
        :snapshots-by-workload="detail.snapshotsByWorkload"
      />
      <LatencyTab
        v-else-if="activeTab === 'latency'"
        :multiple="detail.workloads.value.length > 1"
        :snapshots="detail.snapshots.value"
        :annotations="detail.annotations.value"
      />
      <ThroughputTab
        v-else-if="activeTab === 'throughput'"
        :workloads="detail.workloads.value"
        :all-samples="detail.allSamples.value"
        :snapshots="detail.snapshots.value"
        :annotations="detail.annotations.value"
      />
      <ConnectionsTab
        v-else-if="activeTab === 'connections'"
        :workloads="detail.workloads.value"
        :snapshots="detail.snapshots.value"
        :latest="detail.latest.value"
      />
      <ErrorsTab
        v-else-if="activeTab === 'errors'"
        :filtered="Boolean(detail.selected.value)"
        :snapshots="detail.snapshots.value"
        :logs="detail.logs.value"
        :latest="detail.latest.value"
      />
      <LogsTab v-else-if="activeTab === 'logs'" :logs="detail.logs.value" />
      <ConfigTab v-else-if="activeTab === 'config'" :run="detail.run.value" />
      <NotesTab
        v-else
        :run="detail.run.value"
        :annotations="detail.annotations.value"
        @add="detail.addAnnotation"
      />
    </KeepAlive>
  </section>
</template>

<style scoped>
.run-detail, .run-detail :deep(.run-tab-grid), .run-detail :deep(.run-tab-panel) { min-width: 0; grid-template-columns: minmax(0, 1fr); }
.run-tools { display: flex; align-items: center; justify-content: space-between; flex-wrap: wrap; gap: 12px; border-bottom: 1px solid var(--line-default); }
.run-tools .run-tabs { gap: 6px; border: none; background: none; padding: 0; flex-wrap: nowrap; overflow-x: auto; border-radius: 0; }
.run-tools .run-tabs button {
  padding: 12px; font-size: .9rem; font-weight: 530; white-space: nowrap; border: 0; border-bottom: 2px solid transparent;
  background: none; box-shadow: none; border-radius: 0;
}
.run-tools .run-tabs button[aria-current="page"] { border-color: var(--accent-primary); font-weight: 650; }
.run-tools select { width: fit-content; max-width: min(260px,100%); margin-bottom: 5px; }
.run-detail :deep(.panel-head.split) { flex-wrap: wrap; }
.run-detail :deep(.log-row code) { white-space: pre-wrap; overflow-wrap: anywhere; }
.run-detail :deep(.log-row) { font-size: .84rem; }
.run-detail :deep(.log-row span) { flex-shrink: 0; }
@media (max-width: 680px) {
  .run-tools .run-tabs { gap: 0; width: 100%; justify-content: space-between; }
  .run-tools .run-tabs button { font-size: 13px; padding-inline: 7px; }
  .run-detail :deep(.log-row) { flex-wrap: wrap; }
  .run-detail :deep(.logs-toolbar) { flex-wrap: wrap; }
}
</style>
