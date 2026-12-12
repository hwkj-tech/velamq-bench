<script setup lang="ts">
import { onMounted, ref } from 'vue';
import { ArrowLeft, Edit, Flag, History, Layers3, Play } from 'lucide-vue-next';
import { useRouter } from 'vue-router';
import { useI18n } from 'vue-i18n';
import { api, apiGet } from '@/api/client';
import AppEmpty from '@/components/feedback/AppEmpty.vue';
import AppError from '@/components/feedback/AppError.vue';
import { useCopy } from '@/composables/useCopy';
import { useRuntimeStore } from '@/stores/runtime';
import { useProfilesStore } from '@/stores/profiles';
import { stageJobs } from '@/components/bench/draft';
import { protocol } from '@/components/run/metrics';
import type { Run, Scenario, Workload } from '@/api/types';

const props = defineProps<{ id: string }>();
const runtime = useRuntimeStore();
const profiles = useProfilesStore();
const router = useRouter();
const { t, locale } = useI18n();
const { tr } = useCopy();
const scenario = ref<Scenario>();
const runs = ref<Run[]>([]);
const busy = ref(false);
const error = ref('');

onMounted(async () => {
  try {
    [scenario.value, runs.value] = await Promise.all([
      api.scenario(props.id),
      apiGet<Run[]>('/api/v2/runs?limit=100&scenario_id=' + encodeURIComponent(props.id)),
      profiles.load(),
    ]);
  } catch (err) {
    error.value = String(err);
  }
});

async function runAgain() {
  busy.value = true;
  try {
    const response = await api.runScenario(props.id);
    runtime.attach(response.run_id);
    await router.push('/runs/' + response.run_id);
  } catch (err) {
    error.value = String(err);
  } finally {
    busy.value = false;
  }
}

function target(job: Workload) {
  if (job.request) {
    const method = job.kind === 'http' ? job.request.method + ' ' : '';
    return method + job.request.url.split('?')[0];
  }
  const broker = profiles.brokers.find(b => b.id === job.broker_profile_id);
  const address = broker ? broker.protocol + '://' + broker.host + ':' + broker.port : tr('未找到 Broker', 'Missing broker');
  return address + (job.kind === 'conn' ? '' : ' · ' + job.topics.topic_template);
}
</script>

<template>
  <section class="page-stack">
    <AppError :message="error" />
    <template v-if="scenario">
      <div class="page-title">
        <div>
          <h1><RouterLink to="/scenarios" :title="t('scenarios.title')"><ArrowLeft :size="20" /></RouterLink> {{ scenario.name }}</h1>
          <p v-if="scenario.description">{{ scenario.description }}</p>
        </div>
        <div class="topbar-actions">
          <RouterLink class="secondary-action" :to="'/scenarios/' + scenario.id + '/edit'">
            <Edit :size="15" />{{ t('common.edit') }}
          </RouterLink>
          <button class="primary-action" type="button" :disabled="busy || !!runtime.activeRunId" @click="runAgain">
            <Play :size="15" />{{ t('common.run') }}
          </button>
        </div>
      </div>
      <div class="detail-grid">
        <section class="panel">
          <div class="panel-heading"><h2><Layers3 :size="18" />{{ tr('执行计划', 'Execution plan') }}</h2></div>
          <div v-for="(stage, i) in scenario.stages" :key="i">
            <h3>{{ tr('阶段 ', 'Stage ') + (i + 1) }} · {{ 'parallel' in stage ? t('builder.parallel') : t('builder.sequential') }}</h3>
            <div v-for="job in stageJobs(stage)" :key="job.id" class="task">
              <strong><span>{{ protocol(job.kind) }}</span>{{ job.name || job.kind }}</strong>
              <code>{{ target(job) }}</code>
              <p>{{ t('scenarios.clientCount', { count: job.clients }) }} · {{ job.load.total_duration_ms / 1000 }} s · {{ t(`loadShape.${(job.kind === 'sub' || job.kind === 'conn' ? job.load.connect_shape : job.load.message_shape).shape}`) }}</p>
            </div>
          </div>
        </section>
        <section class="panel">
          <div class="panel-heading"><h2><History :size="18" />{{ t('scenarios.runTimeline') }}</h2></div>
          <RouterLink v-for="run in runs" :key="run.id" class="timeline" :to="'/runs/' + run.id">
            <Flag v-if="run.id === scenario.baseline_run_id" :size="15" :aria-label="t('runDetail.baseline')" />
            <span>{{ new Date(run.started_at).toLocaleString(locale, { hour12: false }) }}</span>
            <span class="status-chip" :data-status="run.status">{{ t(`status.${run.status}`) }}</span>
          </RouterLink>
          <AppEmpty v-if="runs.length === 0" :title="t('scenarios.noRuns')" compact />
        </section>
      </div>
    </template>
  </section>
</template>

<style scoped>
.panel-heading { margin-bottom: 20px; }
.detail-grid { align-items: start; }
h3 { font-size: 14px; margin-top: 20px; color: var(--fg-muted); }
.task { display: grid; gap: 8px; border: 1px solid var(--line-default); padding: 16px; border-radius: 9px; margin-top: 10px; overflow-wrap: anywhere; }
.task span { color: var(--accent-primary); margin-right: 10px; }
.task p, code { color: var(--fg-muted); font-size: 13px; }
.timeline { display: flex; align-items: center; gap: 8px; padding-block: 12px; border-top: 1px solid var(--line-default); }
.timeline:hover { color: var(--accent-primary); }
.status-chip { margin-left: auto; }
</style>
