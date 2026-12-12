<script setup lang="ts">
import { computed, onMounted, ref } from 'vue';
import { Globe, Cable, Radio, ChevronRight, Eye, RefreshCw } from 'lucide-vue-next';
import { useRouter } from 'vue-router';
import { useI18n } from 'vue-i18n';
import { useCopy } from '@/composables/useCopy';
import { localTarget } from '@/components/bench/draft';
import { api } from '@/api/client';
import AppEmpty from '@/components/feedback/AppEmpty.vue';
import AppError from '@/components/feedback/AppError.vue';
import AppLoading from '@/components/feedback/AppLoading.vue';
import type { BenchTemplate } from '@/api/types';

const router = useRouter();
const { t, te } = useI18n();
const { tr } = useCopy();
const family = ref('all');
const presets = computed(() => [
  { id: 'get', protocol: 'HTTP', name: 'HTTP GET', url: localTarget, shape: tr('爬坡 · 10 → 100 RPS', 'Ramp · 10 → 100 RPS'), description: tr('从本机健康检查开始，逐步提高请求速率。', 'Ramp up requests against the local health endpoint.') },
  { id: 'post', protocol: 'HTTP', name: 'HTTP POST · JSON', url: localTarget, shape: tr('平稳 · 50 RPS', 'Flat · 50 RPS'), description: tr('发送 JSON 请求体，按预期状态码统计成功响应。', 'Send a JSON body and check response status codes.') },
  { id: 'ws', protocol: 'WebSocket', name: 'WebSocket Echo', url: 'ws://127.0.0.1:9001/echo', shape: tr('平稳 · 10 msg/s', 'Flat · 10 msg/s'), description: tr('填入自己的回显服务地址，测量长连接消息往返延迟。', 'Enter your echo server address to measure round trips over persistent sockets.') },
].filter(item => family.value === 'all' || family.value === item.protocol));
const templates = ref<BenchTemplate[]>([]);
const loading = ref(false);
const error = ref('');
const expandedId = ref('');

const sortedTemplates = computed(() =>
  [...templates.value].sort((a, b) => a.name.localeCompare(b.name)),
);

onMounted(loadTemplates);

async function loadTemplates() {
  loading.value = true;
  error.value = '';
  try {
    templates.value = await api.templates();
  } catch (err) {
    error.value = err instanceof Error ? err.message : String(err);
  } finally {
    loading.value = false;
  }
}

function useTemplate(template: BenchTemplate) {
  router.push({ path: '/scenarios/new', query: { template: template.id } });
}

function templateMeta(template: BenchTemplate) {
  const config = template.config;
  return t('templates.meta', {
    mode: t(`builder.modes.${config.mode}`),
    clients: config.clients,
    seconds: config.duration_secs,
  });
}

function displayName(template: BenchTemplate) {
  const key = `templates.defaults.${template.id}.name`;
  return te(key) ? t(key) : template.name;
}

function displayDescription(template: BenchTemplate) {
  const key = `templates.defaults.${template.id}.description`;
  return te(key) ? t(key) : template.description;
}

function togglePreview(id: string) {
  expandedId.value = expandedId.value === id ? '' : id;
}
</script>

<template>
  <section class="page-stack">
    <div class="page-title">
      <div>
        <h1>{{ t('templates.title') }}</h1>
        <p>{{ t('templates.note') }}</p>
      </div>
      <button class="secondary-action" type="button" @click="loadTemplates">
        <RefreshCw :size="16" />
        {{ t('common.refresh') }}
      </button>
    </div>

    <AppError :message="error" />

    <div class="segmented">
      <button v-for="key in ['all','HTTP','MQTT','WebSocket']" :key="key" type="button" :class="{ active: family === key }" :aria-pressed="family === key" @click="family = key">{{ key === 'all' ? tr('全部', 'All') : key }}</button>
    </div>
    <section class="template-grid">
      <article v-for="item in presets" :key="item.id" class="template-card">
        <div class="template-card-main">
          <small><component :is="item.id === 'ws' ? Cable : Globe" :size="15" />{{ item.protocol }}</small>
          <strong>{{ item.name }}</strong>
          <span>{{ item.description }}</span>
        </div>
        <div class="template-stats">
          <span>{{ item.url }}</span>
          <span>{{ tr('10 个客户端', '10 clients') }} · 60 s · {{ item.shape }}</span>
        </div>
        <div class="scenario-actions">
          <RouterLink class="secondary-action" :to="{ path: '/scenarios/new', query: { preset: item.id } }">{{ t('templates.useTemplate') }}<ChevronRight :size="15" /></RouterLink>
        </div>
      </article>
      <template v-if="family === 'all' || family === 'MQTT'">
        <article v-for="template in sortedTemplates" :key="template.id" class="template-card">
          <div class="template-card-main">
            <small><Radio :size="15" />MQTT</small>
            <strong>{{ displayName(template) }}</strong>
            <span>{{ displayDescription(template) || t('templates.noDescription') }}</span>
          </div>
          <div class="template-stats">
            <span>{{ t(`protocol.${template.config.protocol ?? 'mqtt'}`) }} · {{ template.config.host }}:{{ template.config.port }}{{ template.config.websocket_path || '' }}</span>
            <span>{{ templateMeta(template) }}</span>
          </div>
          <dl v-if="expandedId === template.id" class="template-preview">
            <div><dt>{{ t('fields.mode') }}</dt><dd>{{ t(`builder.modes.${template.config.mode}`) }}</dd></div>
            <div><dt>{{ t('fields.protocol') }}</dt><dd>{{ t(`protocol.${template.config.protocol ?? 'mqtt'}`) }}</dd></div>
            <div><dt>{{ t('fields.clients') }}</dt><dd>{{ template.config.clients }}</dd></div>
            <div><dt>{{ t('fields.ratePerSec') }}</dt><dd>{{ (1000 / template.config.message_interval_ms).toFixed(1) }}</dd></div>
            <div><dt>{{ tr('压测时长', 'Duration') }}</dt><dd>{{ template.config.duration_secs }}s</dd></div>
            <div><dt>QoS</dt><dd>{{ template.config.qos.replace('qos', '') }}</dd></div>
            <div><dt>{{ t('fields.topic') }}</dt><dd>{{ template.config.topic }}</dd></div>
            <div><dt>{{ t('fields.payload') }}</dt><dd>{{ template.config.payload_size }} B</dd></div>
          </dl>
          <div class="scenario-actions">
            <button class="secondary-action" type="button" @click="useTemplate(template)">
              {{ t('templates.useTemplate') }}<ChevronRight :size="15" />
            </button>
            <button class="text-action" type="button" @click="togglePreview(template.id)">
              <Eye :size="15" />
              {{ expandedId === template.id ? t('templates.hidePreview') : t('templates.preview') }}
            </button>
          </div>
        </article>
        <AppEmpty v-if="!loading && sortedTemplates.length === 0 && family === 'MQTT'" :title="t('templates.empty')" compact />
        <AppLoading v-if="loading" :label="t('common.loading')" compact />
      </template>
    </section>
  </section>
</template>

<style scoped>
.segmented { gap: 10px; }
.segmented button { padding: 8px 16px; }
.segmented .active { box-shadow: inset 0 0 0 1px var(--accent-primary); }
.template-grid { grid-template-columns: repeat(auto-fill,minmax(min(330px,100%),1fr)); align-items: start; }
.template-card { border-radius: 12px; box-shadow: var(--shadow-panel); min-width: 0; background: var(--bg-surface); }
.template-card-main { padding: 0; gap: 10px; }
.template-card-main small { display: flex; align-items: center; gap: 6px; color: var(--accent-primary); border: 0; padding: 0; font-weight: 600; font-size: 13px; }
.template-card-main span { min-height: 42px; }
.template-stats { padding-top: 12px; min-width: 0; }
.template-stats span { padding: 0; border: 0; background: transparent; font-size: 13px; }
.template-preview dd { overflow-wrap: anywhere; }
.scenario-actions { justify-content: space-between; }
</style>
