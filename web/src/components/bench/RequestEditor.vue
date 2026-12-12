<script setup lang="ts">
import { computed, ref, watch } from 'vue';
import { Cable, Check, Globe, Plus, Radio, Settings2, Trash2, Unplug } from 'lucide-vue-next';
import { useI18n } from 'vue-i18n';
import { useCopy } from '@/composables/useCopy';
import { useProfilesStore } from '@/stores/profiles';
import { api } from '@/api/client';
import { protocol } from '@/components/run/metrics';
import { methods, ports, resolveBroker, type Entry, type Protocol } from './draft';

const props = defineProps<{ entry: Entry }>();
defineEmits<{ select: [value: Protocol] }>();
const { tr } = useCopy();
const { t } = useI18n();
const profiles = useProfilesStore();
const entry = computed(() => props.entry);
const job = computed(() => entry.value.job);
const request = computed(() => job.value.request);
const broker = computed(() => entry.value.broker);
const tabs = [
  { name: 'HTTP', icon: Globe }, { name: 'MQTT', icon: Radio }, { name: 'WebSocket', icon: Cable },
] as const;
const section = ref<'headers' | 'body' | 'options'>(job.value.kind === 'websocket' ? 'body' : 'headers');
const headerCount = computed(() => entry.value.headers.filter(h => h.enabled && h.key.trim()).length);
const missingBroker = computed(() => job.value.broker_profile_id && !profiles.brokers.some(b => b.id === job.value.broker_profile_id));
const checking = ref(false);
const test = ref('');
const failed = ref(false);
const expected = computed({
  get: () => request.value?.expected_status ?? '',
  set: (value) => { if (request.value) request.value.expected_status = value === '' ? null : Number(value); },
});

watch(() => [job.value.broker_profile_id, broker.value], () => { test.value = ''; }, { deep: true });

async function testConnection() {
  checking.value = true;
  try {
    const result = await api.testBroker(await resolveBroker(entry.value));
    failed.value = !result.ok;
    test.value = result.ok ? t('settings.brokers.connectedIn', { ms: result.elapsed_ms }) : result.error || t('settings.brokers.connectionFailed');
  } catch (err) {
    failed.value = true;
    test.value = err instanceof Error ? err.message : String(err);
  } finally {
    checking.value = false;
  }
}
</script>

<template>
  <section class="panel bench-card">
    <div class="panel-heading">
      <h2><Settings2 :size="20" />{{ tr('请求配置', 'Request') }}</h2>
    </div>
    <div class="protocols">
      <button v-for="tab in tabs" :key="tab.name" type="button" :aria-pressed="protocol(job.kind) === tab.name" @click="$emit('select', tab.name)">
        <component :is="tab.icon" :size="19" />{{ tab.name }}
        <Check v-if="protocol(job.kind) === tab.name" class="tick" :size="11" />
      </button>
    </div>
    <template v-if="request">
      <div class="bench-field">
        <label :for="'url-' + job.id">{{ tr('请求地址', 'Request URL') }}</label>
        <div class="url-bar">
          <select v-if="job.kind === 'http'" v-model="request.method" :aria-label="tr('请求方法', 'Method')" class="control method">
            <option v-for="method in methods" :key="method">{{ method }}</option>
          </select>
          <input :id="'url-' + job.id" v-model.trim="request.url" type="url" class="control" required spellcheck="false" :placeholder="job.kind === 'http' ? 'https://…' : 'wss://…'" />
        </div>
      </div>
      <div>
        <div class="request-tabs">
          <button type="button" :aria-pressed="section === 'headers'" @click="section = 'headers'">
            {{ tr('请求头', 'Headers') }}<span v-if="headerCount">{{ headerCount }}</span>
          </button>
          <button type="button" :aria-pressed="section === 'body'" @click="section = 'body'">
            {{ job.kind === 'http' ? tr('请求体', 'Body') : tr('消息内容', 'Message') }}<b v-if="request.body" />
          </button>
          <button type="button" :aria-pressed="section === 'options'" @click="section = 'options'">{{ tr('高级设置', 'Advanced') }}</button>
        </div>
        <div v-if="section === 'headers'" class="header-editor">
          <div class="header-list">
            <div class="header-row titles"><span /> <span>{{ tr('键名', 'Key') }}</span><span>{{ tr('值', 'Value') }}</span></div>
            <div v-for="(row, index) in entry.headers" :key="index" class="header-row">
              <input v-model="row.enabled" type="checkbox" :aria-label="tr('启用请求头', 'Enable header') + ' ' + (index + 1)" />
              <input v-model="row.key" :disabled="!row.enabled" :aria-label="'Key ' + (index + 1)" placeholder="Key" spellcheck="false" />
              <input v-model="row.value" :disabled="!row.enabled" :aria-label="'Value ' + (index + 1)" placeholder="Value" spellcheck="false" />
              <button type="button" class="bare" :title="t('common.delete')" @click="entry.headers.splice(index, 1)"><Trash2 :size="15" /></button>
            </div>
          </div>
          <button type="button" class="text-action" @click="entry.headers.push({ enabled: true, key: '', value: '' })">
            <Plus :size="15" />{{ tr('添加请求头', 'Add header') }}
          </button>
        </div>
        <div v-else-if="section === 'body'" class="tab-options">
          <textarea v-model="request.body" class="control code-control" rows="5" :aria-label="tr('消息内容', 'Message')" placeholder="{ &quot;message&quot;: &quot;hello&quot; }" spellcheck="false"></textarea>
          <p class="hint">{{ job.kind === 'websocket' ? tr('发送文本后等待一条回复，再发送下一条。', 'Each client waits for one reply before sending another message.') : tr('按原文发送。如需 JSON，请在请求头中指定 Content-Type。', 'Sent as written. Set the Content-Type header for JSON.') }}</p>
        </div>
        <div v-else class="tab-options">
          <label class="bench-field">{{ tr('采样间隔', 'Sample interval') }} (ms)<input v-model.number="job.sample_interval_ms" class="control" type="number" min="1" max="60000" required /></label>
          <label v-if="job.load.connect_shape.shape === 'flat'" class="bench-field">
            {{ tr('每秒启动客户端数', 'Client launches per second') }}
            <input v-model.number="job.load.connect_shape.rate" class="control" type="number" min="0.001" step="any" required />
          </label>
          <p v-if="job.kind === 'http'" class="hint">{{ tr('复用连接，不自动跟随重定向。HTTPS 使用系统证书校验。', 'Connections are pooled. Redirects are disabled. HTTPS uses system trust roots.') }}</p>
          <p class="hint">{{ tr('请求配置会保存在本机运行记录中。请使用测试凭据。', 'Request settings are saved with run history. Use test credentials.') }}</p>
        </div>
      </div>
      <div class="request-footer">
        <label class="bench-field">{{ tr('请求超时', 'Timeout') }}
          <span class="unit-input"><input v-model.number="request.timeout_ms" class="control" type="number" min="1" max="300000" required /><span>ms</span></span>
        </label>
        <label v-if="job.kind === 'http'" class="bench-field">{{ tr('预期状态码', 'Expected status') }}
          <input v-model="expected" class="control" type="number" min="100" max="599" :placeholder="tr('2xx（默认）', '2xx (default)')" />
        </label>
        <p v-else class="hint">{{ tr('每个客户端保持独立的 WebSocket 连接。', 'One persistent socket per client.') }}</p>
      </div>
    </template>
    <template v-else>
      <div class="sheet-grid">
        <label>{{ t('builder.brokerProfile') }}
          <select v-model="job.broker_profile_id" class="control">
            <option value="">{{ tr('直接填写地址', 'Enter address') }}</option>
            <option v-if="missingBroker" disabled :value="job.broker_profile_id">{{ tr('配置已删除，请重新选择', 'Missing profile') }}</option>
            <option v-for="item in profiles.brokers" :key="item.id" :value="item.id">{{ item.name }} · {{ item.host }}:{{ item.port }}</option>
          </select>
        </label>
        <label>{{ tr('操作类型', 'Operation') }}
          <select v-model="job.kind" class="control">
            <option v-for="kind in ['pub','sub','conn']" :key="kind" :value="kind">{{ t(`builder.modes.${kind}`) }}</option>
          </select>
        </label>
        <template v-if="!job.broker_profile_id">
          <label>{{ tr('传输协议', 'Transport') }}
            <select v-model="broker.protocol" class="control" @change="broker.port = ports[broker.protocol]">
              <option v-for="(_, key) in ports" :key="key" :value="key">{{ t(`protocol.${key}`) }}</option>
            </select>
          </label>
          <label>{{ tr('协议版本', 'Version') }}
            <select v-model="broker.mqtt_version" class="control"><option value="v3_1_1">MQTT 3.1.1</option><option value="v5_0">MQTT 5.0</option></select>
          </label>
          <label>{{ t('quick.host') }}<input v-model.trim="broker.host" class="control" required /></label>
          <label>{{ t('fields.port') }}<input v-model.number="broker.port" class="control" type="number" min="1" max="65535" required /></label>
          <label v-if="broker.protocol === 'ws' || broker.protocol === 'wss'">{{ t('fields.websocketPath') }}<input v-model="broker.websocket_path" class="control" /></label>
        </template>
        <template v-if="job.kind !== 'conn'">
          <label>{{ t('fields.topic') }}<input v-model.trim="job.topics.topic_template" class="control" required /></label>
          <label>QoS<select v-model="job.qos" class="control"><option v-for="i in [0,1,2]" :key="i" :value="'qos' + i">{{ i }}</option></select></label>
        </template>
        <template v-if="job.kind === 'pub'">
          <label>{{ tr('消息载荷', 'Payload') }}
            <select v-model="job.payload_profile_id" class="control">
              <option :value="null">{{ entry.payload ? entry.payload.size + ' B' : tr('默认载荷', 'Default payload') }}</option>
              <option v-for="p in profiles.payloads" :key="p.id" :value="p.id" :disabled="p.kind.kind === 'csv_replay'">{{ p.name }}</option>
            </select>
          </label>
          <label class="checkbox-row"><input v-model="job.retain" type="checkbox" />{{ tr('保留消息', 'Retain') }}</label>
        </template>
      </div>
      <div class="panel-heading">
        <button class="secondary-action" type="button" :disabled="checking || !broker.host || !broker.port || Boolean(missingBroker)" @click="testConnection"><Unplug :size="15" />{{ checking ? t('common.loading') : t('builder.testConnection') }}</button>
        <RouterLink to="/settings/brokers" class="text-action">{{ tr('认证与 TLS 配置', 'Auth & TLS profiles') }}</RouterLink>
      </div>
      <p v-if="test" class="hint" :class="{ 'error-text': failed }">{{ test }}</p>
      <p v-else-if="!job.broker_profile_id" class="hint">{{ tr('测试或运行时会保存此 Broker。', 'Testing or running saves this broker.') }}</p>
    </template>
  </section>
</template>
