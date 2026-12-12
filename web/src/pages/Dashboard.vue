<script setup lang="ts">
import { onActivated, onDeactivated, watch } from 'vue';
import { ArrowRight, ChevronRight, History, ChartNoAxesCombined } from 'lucide-vue-next';
import { useI18n } from 'vue-i18n';
import { useCopy } from '@/composables/useCopy';
import { useRunsStore } from '@/stores/runs';
import { useRuntimeStore } from '@/stores/runtime';
import { useProfilesStore } from '@/stores/profiles';
import { runProtocols } from '@/components/run/metrics';
import ScenarioBuilder from './ScenarioBuilder.vue';

const runs = useRunsStore();
const runtime = useRuntimeStore();
const profiles = useProfilesStore();
const { t, locale } = useI18n();
const { tr } = useCopy();

let first = true;
let visible = false;
onActivated(() => {
  visible = true;
  void runs.load(5);
  if (!first) void profiles.load().catch(() => {});
  first = false;
});
onDeactivated(() => { visible = false; });
watch(() => runtime.activeRunId, () => { if (visible) void runs.load(5); });
</script>

<template>
  <section class="page-stack">
    <ScenarioBuilder quick />
    <section class="panel recent">
      <div class="panel-heading">
        <h2><History :size="20" />{{ tr('最近运行', 'Recent runs') }}</h2>
        <RouterLink class="text-action" to="/runs">{{ t('common.view') }}<ArrowRight :size="15" /></RouterLink>
      </div>
      <div v-if="runs.list.length">
        <div class="record labels"><span>{{ t('runs.table.name') }}</span><span>{{ t('fields.protocol') }}</span><span>{{ t('runs.table.status') }}</span><span>{{ tr('耗时', 'Duration') }}</span><span>{{ t('runs.table.startedAt') }}</span></div>
        <RouterLink v-for="run in runs.list.slice(0,5)" :key="run.id" class="record" :to="'/runs/' + run.id">
          <strong>{{ run.name }}</strong>
          <span>{{ runProtocols(run).join(' / ') }}</span>
          <span class="status-chip" :data-status="run.status">{{ t(`status.${run.status}`) }}</span>
          <span>{{ run.stopped_at ? ((Date.parse(run.stopped_at) - Date.parse(run.started_at)) / 1000).toFixed(1) + ' s' : '—' }}</span>
          <time>{{ new Date(run.started_at).toLocaleString(locale, { hour12: false }) }}</time>
          <ChevronRight :size="15" />
        </RouterLink>
      </div>
      <div v-else class="empty">
        <ChartNoAxesCombined :size="25" />
        {{ runs.error || (runs.loading ? t('common.loading') : tr('暂无运行记录，完成首次压测后可在这里查看结果', 'Your recent results will appear here after your first test.')) }}
      </div>
    </section>
  </section>
</template>

<style scoped>
.recent { padding: 20px 25px 8px; }
.recent .panel-heading { margin-bottom: 13px; }
.empty { display: flex; justify-content: center; align-items: center; min-height: 90px; gap: 12px; color: var(--fg-soft); font-size: 13px; }
.empty svg { color: var(--accent-primary); }
.record { display: grid; gap: 16px; align-items: center; min-height: 52px; grid-template-columns: 2fr 1fr .85fr .9fr 1.25fr 16px; padding-inline: 14px; border-bottom: 1px solid var(--line-default); font-size: 13px; color: var(--fg-muted); }
.record strong { overflow: hidden; white-space: nowrap; text-overflow: ellipsis; font-weight: 550; color: var(--fg-default); }
.record:last-child { border: 0; }
.record .status-chip { justify-self: start; }
.record:hover, .labels { background: var(--bg-inset); }
.labels { font-size: 12px; min-height: 36px; border: 0; }
@media(max-width:860px) {
  .recent { padding: 16px; }
  .record { grid-template-columns: minmax(0,1fr) auto auto; padding: 6px 0; }
  .record > :is(time, :nth-child(2), :nth-child(4)), .labels { display: none; }
}
</style>
