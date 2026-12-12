<script setup lang="ts">
import { computed, onMounted, ref } from 'vue';
import { useRoute, useRouter } from 'vue-router';
import { useI18n } from 'vue-i18n';
import { ArrowLeft, Bookmark, Play, Plus, RotateCcw, Save, Trash2, X } from 'lucide-vue-next';
import { api } from '@/api/client';
import type { Scenario, ScenarioStage, Workload } from '@/api/types';
import { useProfilesStore } from '@/stores/profiles';
import { useRuntimeStore } from '@/stores/runtime';
import { useCopy } from '@/composables/useCopy';
import { useToast } from '@/composables/useToast';
import AppError from '@/components/feedback/AppError.vue';
import AppLoading from '@/components/feedback/AppLoading.vue';
import RequestEditor from '@/components/bench/RequestEditor.vue';
import LoadEditor from '@/components/bench/LoadEditor.vue';
import { protocol } from '@/components/run/metrics';
import { edit, newWorkload, prepare, stageJobs, targetName, useMqttTemplate, type Entry, type Protocol } from '@/components/bench/draft';
import '@/theme/bench.css';

interface Slot { current: Entry; cache: Partial<Record<Protocol, Entry>> }
interface Stage { mode: 'parallel' | 'sequential'; slots: Slot[] }
const props = defineProps<{ id?: string; quick?: boolean }>();
const { t, te } = useI18n();
const { tr } = useCopy();
const toast = useToast();
const profiles = useProfilesStore();
const runtime = useRuntimeStore();
const router = useRouter();
const route = useRoute();
const busy = ref(false);
const error = ref('');
const form = ref<HTMLFormElement>();
const dialog = ref<HTMLDialogElement>();
const loading = ref(!props.quick);
const ready = ref(Boolean(props.quick));
const slot = (current = edit()): Slot => ({ current, cache: {} });
const stage = (): Stage => ({ mode: 'parallel', slots: [slot()] });
const stages = ref<Stage[]>([stage()]);
const saved = ref<Scenario>();
const name = ref('');
const description = ref('');
const active = computed(() => stages.value[0]!.slots[0]!.current);

function select(item: Slot, family: Protocol) {
  const before = item.current;
  const key = protocol(before.job.kind);
  if (key === family) return;
  item.cache[key] = before;
  const next = item.cache[family] ?? edit(newWorkload(family === 'MQTT' ? 'pub' : family === 'HTTP' ? 'http' : 'websocket'));
  next.job.name = before.job.name;
  item.current = next;
  error.value = '';
}

function reset() {
  stages.value = [stage()];
  name.value = description.value = error.value = '';
}

onMounted(async () => {
  try {
    await profiles.load();
    if (props.id) {
      const result = await api.scenario(props.id);
      saved.value = result;
      name.value = result.name;
      description.value = result.description;
      stages.value = result.stages.map(s => ({
        mode: 'parallel' in s ? 'parallel' : 'sequential',
        slots: stageJobs(s).length ? stageJobs(s).map(job => slot(edit(job))) : [slot()],
      }));
      if (!stages.value.length) stages.value = [stage()];
      if (route.path.endsWith('/run')) await launch(result.id);
    } else if (!props.quick && route.query.template) {
      const template = (await api.templates()).find(item => item.id === route.query.template);
      if (!template) throw new Error(t('templates.notFound'));
      const prefix = 'templates.defaults.' + template.id;
      name.value = te(prefix + '.name') ? t(prefix + '.name') : template.name;
      description.value = te(prefix + '.description') ? t(prefix + '.description') : template.description;
      stages.value = [{ mode: 'parallel', slots: [slot(useMqttTemplate(template.config))] }];
    } else if (!props.quick && route.query.preset) {
      const preset = route.query.preset;
      const job = newWorkload(preset === 'ws' ? 'websocket' : 'http');
      if (preset === 'post' && job.request) {
        job.request.method = 'POST';
        job.request.body = '{\n  "message": "hello"\n}';
        job.request.headers['Content-Type'] = 'application/json';
        job.load.message_shape = { shape: 'flat', rate: 50 };
      }
      name.value = preset === 'ws' ? 'WebSocket Echo' : preset === 'post' ? 'HTTP POST · JSON' : 'HTTP GET';
      stages.value = [{ mode: 'parallel', slots: [slot(edit(job))] }];
    }
    ready.value = true;
  } catch (err) {
    error.value = String(err);
    if (saved.value) ready.value = true;
  } finally {
    loading.value = false;
  }
});

function validate(entry: Entry) {
  const { job, headers } = entry;
  if (job.request) {
    const launch = job.load.connect_shape;
    if (launch.shape === 'flat' && !(launch.rate > 0)) throw new Error(tr('请在高级设置中填写有效的客户端启动速率', 'Set a positive client launch rate in Advanced'));
    const url = new URL(job.request.url);
    if (job.kind === 'http' ? !['http:', 'https:'].includes(url.protocol) : !['ws:', 'wss:'].includes(url.protocol)) {
      throw new Error(tr('请求地址与所选协议不匹配', 'URL scheme does not match the selected protocol'));
    }
    if (url.username || url.password || url.hash) {
      throw new Error(tr('地址中不能包含身份凭据或片段标识符', 'Remove URL credentials and fragments'));
    }
    const seen = new Set<string>();
    for (const row of headers) {
      if (!row.enabled || (!row.key && !row.value)) continue;
      const key = row.key.trim().toLowerCase();
      if (!key || seen.has(key)) throw new Error(tr('请填写不重复的请求头键名', 'Use a unique name for each header'));
      seen.add(key);
    }
  }
  if (job.kind === 'pub' && job.payload_profile_id && profiles.payloads.find(p => p.id === job.payload_profile_id)?.kind.kind === 'csv_replay') {
    throw new Error(tr('请选择固定字节、JSON 或计数器载荷', 'Select a fixed, JSON or counter payload'));
  }
  if (!Number.isInteger(job.sample_interval_ms) || job.sample_interval_ms < 1 || job.sample_interval_ms > 60000) {
    throw new Error(tr('采样间隔应为 1 至 60000 毫秒', 'Sample interval must be 1–60000 ms'));
  }
}

function openSave() {
  if (!form.value?.reportValidity()) return;
  name.value = targetName(active.value).slice(0, 120);
  description.value = error.value = '';
  dialog.value?.showModal();
}

async function launch(id: string) {
  const response = await api.runScenario(id);
  runtime.attach(response.run_id);
  await router.push('/runs/' + response.run_id);
}

async function submit(mode: 'save' | 'once' | 'both') {
  if (!ready.value || busy.value || !form.value?.reportValidity()) return;
  if (mode !== 'once' && !name.value.trim()) return;
  busy.value = true;
  error.value = '';
  try {
    for (const group of stages.value) {
      for (const item of group.slots) validate(item.current);
    }
    const plan: ScenarioStage[] = [];
    for (const group of stages.value) {
      const workloads: Workload[] = [];
      for (const item of group.slots) workloads.push(await prepare(item.current));
      plan.push(group.mode === 'parallel' ? { parallel: { workloads } } : { sequential: { workloads } });
    }
    const now = new Date().toISOString();
    const scenario: Scenario = {
      id: saved.value?.id || '',
      name: props.quick && mode === 'once' ? targetName(active.value) : name.value || targetName(active.value),
      description: props.quick && mode === 'once' ? '' : description.value,
      tags: saved.value?.tags ?? (props.quick && mode === 'once' ? ['quick'] : []),
      stages: plan,
      baseline_run_id: saved.value?.baseline_run_id ?? null,
      created_at: saved.value?.created_at || now,
      updated_at: now,
    };
    if (mode === 'once') {
      const response = await api.startAdHoc(scenario);
      runtime.attach(response.run_id);
      await router.push('/runs/' + response.run_id);
      return;
    }
    const result = scenario.id ? await api.updateScenario(scenario) : await api.createScenario(scenario);
    if (!props.quick) saved.value = result;
    dialog.value?.close();
    toast.success(tr('场景已保存', 'Scenario saved'));
    if (mode === 'both') await launch(result.id);
    else await router.push('/scenarios/' + result.id);
  } catch (err) {
    error.value = err instanceof Error ? err.message : String(err);
    if (!dialog.value?.open) toast.error(error.value);
  } finally {
    busy.value = false;
  }
}
</script>

<template>
  <form ref="form" class="page-stack" @submit.prevent>
    <div class="page-title bench-heading">
      <h1 v-if="quick">{{ t('quick.title') }}</h1>
      <h1 v-else class="scenario-title">
        <RouterLink class="bare" :title="t('scenarios.title')" to="/scenarios"><ArrowLeft :size="21" /></RouterLink>
        {{ saved ? tr('编辑场景', 'Edit scenario') : t('scenarios.new') }}
      </h1>
      <div class="page-title-actions">
        <template v-if="quick">
          <button type="button" class="text-action" :disabled="busy" @click="reset"><RotateCcw :size="15" />{{ tr('重置', 'Reset') }}</button>
          <button type="button" class="secondary-action" :disabled="busy" @click="openSave"><Bookmark :size="16" />{{ tr('保存为场景', 'Save scenario') }}</button>
        </template>
        <template v-else>
          <button type="button" class="secondary-action" :disabled="busy || !ready" @click="submit('save')"><Save :size="15" />{{ t('common.save') }}</button>
          <button type="button" class="secondary-action" :disabled="busy || !ready || !!runtime.activeRunId" @click="submit('once')">{{ t('builder.runOnce') }}</button>
        </template>
        <RouterLink v-if="runtime.activeRunId" class="primary-action" :to="'/runs/' + runtime.activeRunId"><Play :size="15" />{{ tr('查看运行', 'View run') }}</RouterLink>
        <button v-else type="button" class="primary-action" :disabled="busy || !ready" @click="submit(quick ? 'once' : 'both')">
          <Play :size="15" fill="currentColor" />{{ busy ? t('quick.starting') : quick ? tr('开始压测', 'Start test') : t('builder.saveAndRun') }}
        </button>
      </div>
    </div>
    <AppError :message="error" />
    <AppLoading v-if="loading" :label="t('common.loading')" />
    <template v-if="ready">
      <div v-if="!quick" class="panel sheet-grid">
        <label>{{ tr('场景名称', 'Scenario name') }}<input v-model.trim="name" class="control" :placeholder="tr('输入场景名称', 'Name your scenario')" required maxlength="120" /></label>
        <label>{{ t('fields.description') }}<input v-model="description" class="control" :placeholder="tr('可选', 'Optional')" /></label>
      </div>
      <section v-for="(group, index) in stages" :key="index" class="page-stack">
        <div v-if="!quick" class="stage-toolbar">
          <strong>{{ tr('阶段 ', 'Stage ') + (index + 1) }}</strong>
          <select v-model="group.mode" class="control compact" :aria-label="t('builder.stageStrategy')">
            <option value="parallel">{{ t('builder.parallel') }}</option><option value="sequential">{{ t('builder.sequential') }}</option>
          </select>
          <button v-if="stages.length > 1" type="button" class="bare" :title="t('a11y.removeStep')" @click="stages.splice(index, 1)"><Trash2 :size="16" /></button>
          <button class="text-action" type="button" @click="group.slots.push(slot())"><Plus :size="16" />{{ tr('添加负载', 'Add workload') }}</button>
        </div>
        <div v-for="(item, i) in group.slots" :key="item.current.job.id" class="workload-editor">
          <div v-if="!quick" class="stage-toolbar">
            <input v-model="item.current.job.name" class="control" :aria-label="tr('负载名称', 'Workload name')" :placeholder="tr('负载名称（可选）', 'Workload name (optional)')" />
            <button type="button" class="bare" :disabled="group.slots.length < 2" :title="t('a11y.removeWorkload')" @click="group.slots.splice(i, 1)"><Trash2 :size="16" /></button>
          </div>
          <div class="bench-layout">
            <RequestEditor :entry="item.current" @select="select(item, $event)" />
            <LoadEditor :workload="item.current.job" />
          </div>
        </div>
      </section>
      <button v-if="!quick" class="secondary-action" type="button" @click="stages.push(stage())"><Plus :size="16" />{{ t('builder.addStep') }}</button>
    </template>
  </form>
  <dialog v-if="quick" ref="dialog" class="editor-dialog">
    <form @submit.prevent="submit('save')">
      <div class="panel-heading">
        <h2>{{ tr('保存为场景', 'Save scenario') }}</h2>
        <button type="button" class="bare" :title="t('common.close')" @click="dialog?.close()"><X :size="17" /></button>
      </div>
      <label class="bench-field">{{ tr('场景名称', 'Scenario name') }}<input v-model.trim="name" required autofocus class="control" maxlength="120" /></label>
      <label class="bench-field">{{ t('fields.description') }}<textarea v-model="description" class="control" /></label>
      <p class="hint">{{ tr('请求配置会保存在本机。请使用测试凭据。', 'The configuration is saved locally. Use test credentials.') }}</p>
      <AppError :message="error" />
      <div class="page-title-actions">
        <button class="secondary-action" type="button" @click="dialog?.close()">{{ t('common.cancel') }}</button>
        <button class="primary-action" type="submit" :disabled="busy || !name">{{ t('common.save') }}</button>
      </div>
    </form>
  </dialog>
</template>

<style scoped>
.stage-toolbar, .scenario-title { display: flex; align-items: center; flex-wrap: wrap; gap: 10px; }
.stage-toolbar .text-action { margin-left: auto; }
.stage-toolbar input { flex: 1; }
.workload-editor { display: grid; gap: 12px; grid-template-columns: minmax(0,1fr); }
</style>
