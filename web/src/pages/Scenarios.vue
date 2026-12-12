<script setup lang="ts">
import { computed, onMounted, ref } from 'vue';
import { Edit, Play, Plus, Trash2 } from 'lucide-vue-next';
import { useRouter } from 'vue-router';
import { useI18n } from 'vue-i18n';
import { useScenariosStore } from '@/stores/scenarios';
import { stageJobs } from '@/components/bench/draft';
import { protocol } from '@/components/run/metrics';
import { useRuntimeStore } from '@/stores/runtime';
import { useCopy } from '@/composables/useCopy';
import { api } from '@/api/client';
import { useToast } from '@/composables/useToast';
import AppEmpty from '@/components/feedback/AppEmpty.vue';

const scenarios = useScenariosStore();
const router = useRouter();
const { t } = useI18n();
const toast = useToast();
const { tr } = useCopy();
const runtime = useRuntimeStore();
const busy = ref(false);
const search = ref('');
const items = computed(() => scenarios.list.map(s => {
  const jobs = s.stages.flatMap(stageJobs);
  return { ...s, protocols: [...new Set(jobs.map(job => protocol(job.kind)))].join(' + '), count: jobs.length };
}).filter(s => [s.name, s.description, s.protocols, ...s.tags].join(' ').toLowerCase().includes(search.value.toLowerCase())));
onMounted(() => scenarios.load().catch(err => toast.error(String(err))));

async function runScenario(id: string) {
  busy.value = true;
  try {
    const response = await api.runScenario(id);
    runtime.attach(response.run_id);
    await router.push('/runs/' + response.run_id);
  } catch (err) {
    toast.error(String(err));
  } finally {
    busy.value = false;
  }
}

async function removeScenario(id: string, name: string) {
  if (!window.confirm(t('scenarios.confirmDelete', { name }))) return;
  try {
    await scenarios.remove(id);
    toast.success(t('scenarios.deleted'));
  } catch (err) {
    toast.error(err instanceof Error ? err.message : String(err));
  }
}
</script>

<template>
  <section class="page-stack">
    <div class="page-title">
      <div>
        <h1>{{ t('scenarios.title') }}</h1>
        <p>{{ t('scenarios.subtitle') }}</p>
      </div>
      <RouterLink class="primary-action" to="/scenarios/new">
        <Plus :size="16" />
        {{ t('scenarios.new') }}
      </RouterLink>
    </div>
    <input v-if="scenarios.list.length" v-model.trim="search" class="control" type="search" :aria-label="tr('搜索场景', 'Find scenario')" :placeholder="tr('搜索名称、标签或协议', 'Filter by name, tag or protocol')" />
    <section>
      <div class="scenario-grid">
        <article v-for="scenario in items" :key="scenario.id" class="panel scenario-card">
          <RouterLink class="scenario-card-main" :to="`/scenarios/${scenario.id}`">
            <small>{{ scenario.protocols }} · {{ tr(scenario.count + ' 个负载', scenario.count + ' workloads') }}</small>
            <strong>{{ scenario.name }}</strong>
            <span>{{ scenario.description || t('scenarios.noDescription') }}</span>
            <span v-if="scenario.tags.length">{{ scenario.tags.join(', ') }}</span>
          </RouterLink>
          <div class="scenario-actions">
            <button class="primary-action" type="button" :disabled="busy || !!runtime.activeRunId" @click="runScenario(scenario.id)">
              <Play :size="15" />
              {{ t('common.run') }}
            </button>
            <RouterLink class="secondary-action" :to="`/scenarios/${scenario.id}/edit`">
              <Edit :size="15" />
              {{ t('common.edit') }}
            </RouterLink>
            <button class="secondary-action danger" type="button" @click="removeScenario(scenario.id, scenario.name)">
              <Trash2 :size="15" />
              {{ t('common.delete') }}
            </button>
          </div>
        </article>
        <AppEmpty v-if="!items.length" :title="search ? tr('未找到匹配的场景', 'No matching scenarios') : t('scenarios.empty')">
          <RouterLink to="/templates" class="text-action">{{ tr('从模板创建', 'Start from a template') }}</RouterLink>
        </AppEmpty>
      </div>
    </section>
  </section>
</template>

<style scoped>
.scenario-grid { grid-template-columns: repeat(auto-fill,minmax(min(350px,100%),1fr)); }
.scenario-card { align-content: space-between; border-radius: 12px; padding: 20px; }
.scenario-card-main small { background: var(--accent-primary-soft); color: var(--accent-primary); border: none; border-radius: 6px; }
.scenario-card-main:hover strong { color: var(--accent-primary); }
.app-feedback { grid-column: 1 / -1; min-height: 220px; align-content: center; background: var(--bg-surface); border-radius: 12px; }
</style>
