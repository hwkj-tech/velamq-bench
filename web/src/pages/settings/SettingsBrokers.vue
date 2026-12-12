<script setup lang="ts">
import { computed, nextTick, onMounted, reactive, ref } from 'vue';
import { Activity, Copy, Edit, LockKeyhole, MessageSquareWarning, PlugZap, Plus, RadioTower, Save, Server, ShieldCheck, Trash2, X } from 'lucide-vue-next';
import { useI18n } from 'vue-i18n';
import { api } from '@/api/client';
import { useProfilesStore } from '@/stores/profiles';
import AppEmpty from '@/components/feedback/AppEmpty.vue';
import AppError from '@/components/feedback/AppError.vue';
import { useToast } from '@/composables/useToast';
import type { BrokerProfile, BrokerProtocol, MqttVersion, QosLevel, UserProperty } from '@/api/types';

type AuthMode = 'none' | 'user_password';
type TlsMode = 'system_ca' | 'custom_ca' | 'mutual_tls';
interface BrokerForm {
  id: string;
  name: string;
  protocol: BrokerProtocol;
  mqtt_version: MqttVersion;
  host: string;
  port: number;
  websocket_path: string | null;
  keepalive_secs: number;
  connection_timeout_secs: number;
  clean_session: boolean;
  auth_mode: AuthMode;
  username: string;
  password: string;
  tls_mode: TlsMode;
  ca_pem: string;
  client_cert_pem: string;
  client_key_pem: string;
  insecure_skip_verify: boolean;
  alpn_protocols: string;
  session_expiry_interval_secs: number | null;
  receive_maximum: number | null;
  maximum_packet_size: number | null;
  topic_alias_maximum: number | null;
  request_problem_information: boolean;
  request_response_information: boolean;
  user_properties: UserProperty[];
  will_enabled: boolean;
  will_topic: string;
  will_payload: string;
  will_qos: QosLevel;
  will_retain: boolean;
  will_delay_interval_secs: number | null;
  will_message_expiry_interval_secs: number | null;
  will_content_type: string;
}

const profiles = useProfilesStore();
const { t } = useI18n();
const toast = useToast();
const editing = ref(false);
const busy = ref(false);
const error = ref('');
const testResult = ref('');
const testTone = ref<'idle' | 'testing' | 'success' | 'failed'>('idle');
const testingId = ref('');
const attempted = ref(false);
const query = ref('');
const initialFingerprint = ref('');
const protocolOptions: BrokerProtocol[] = ['mqtt', 'mqtts', 'ws', 'wss'];
const versionOptions: MqttVersion[] = ['v3_1_1', 'v5_0'];

function blankForm(): BrokerForm {
  return {
    id: '', name: '', protocol: 'mqtt', mqtt_version: 'v3_1_1', host: '127.0.0.1', port: 1883,
    websocket_path: null, keepalive_secs: 30, connection_timeout_secs: 10, clean_session: true,
    auth_mode: 'none', username: '', password: '', tls_mode: 'system_ca', ca_pem: '', client_cert_pem: '', client_key_pem: '',
    insecure_skip_verify: false, alpn_protocols: '', session_expiry_interval_secs: null,
    receive_maximum: null, maximum_packet_size: null, topic_alias_maximum: null,
    request_problem_information: true, request_response_information: false, user_properties: [],
    will_enabled: false, will_topic: '', will_payload: '', will_qos: 'qos0', will_retain: false,
    will_delay_interval_secs: null, will_message_expiry_interval_secs: null, will_content_type: 'text/plain',
  };
}

const form = reactive<BrokerForm>(blankForm());
const isWebSocket = computed(() => form.protocol === 'ws' || form.protocol === 'wss');
const isTls = computed(() => form.protocol === 'mqtts' || form.protocol === 'wss');
const isMqtt5 = computed(() => form.mqtt_version === 'v5_0');
const formFingerprint = computed(() => JSON.stringify(form));
const isDirty = computed(() => editing.value && formFingerprint.value !== initialFingerprint.value);
const endpointPreview = computed(() => {
  const path = isWebSocket.value ? (form.websocket_path || '/mqtt') : '';
  return `${form.protocol}://${form.host.trim() || 'broker.example.com'}:${form.port || defaultPort(form.protocol)}${path}`;
});
const editorState = computed(() => {
  if (isDirty.value) return t('settings.brokers.unsaved');
  return form.id ? t('settings.brokers.saved') : t('settings.brokers.newProfile');
});
const filteredBrokers = computed(() => {
  const keyword = query.value.trim().toLowerCase();
  if (!keyword) return profiles.brokers;
  return profiles.brokers.filter((broker) =>
    [broker.name, broker.host, broker.protocol, broker.mqtt_version].some((value) => value.toLowerCase().includes(keyword)),
  );
});
const fieldErrors = computed<Record<string, string>>(() => {
  const issues: Record<string, string> = {};
  if (!form.host.trim()) issues.host = t('settings.brokers.validation.host');
  if (!Number.isInteger(form.port) || form.port < 1 || form.port > 65535) issues.port = t('settings.brokers.validation.port');
  if (!Number.isInteger(form.keepalive_secs) || form.keepalive_secs < 1 || form.keepalive_secs > 3600) issues.keepalive = t('settings.brokers.validation.keepalive');
  if (!Number.isInteger(form.connection_timeout_secs) || form.connection_timeout_secs < 1 || form.connection_timeout_secs > 300) issues.timeout = t('settings.brokers.validation.timeout');
  if (isWebSocket.value && (!form.websocket_path || !form.websocket_path.startsWith('/'))) issues.websocket_path = t('settings.brokers.validation.websocketPath');
  if (isTls.value && form.tls_mode === 'custom_ca' && !form.ca_pem.trim()) issues.ca_pem = t('settings.brokers.validation.caCertificate');
  if (isTls.value && form.tls_mode === 'mutual_tls' && (!form.client_cert_pem.trim() || !form.client_key_pem.trim())) {
    issues.client_cert_pem = t('settings.brokers.validation.clientCertificatePair');
    issues.client_key_pem = t('settings.brokers.validation.clientCertificatePair');
  }
  if (form.will_enabled && !form.will_topic.trim()) issues.will_topic = t('settings.brokers.validation.willTopic');
  if (isMqtt5.value) {
    if (hasValue(form.session_expiry_interval_secs) && (!Number.isInteger(form.session_expiry_interval_secs) || form.session_expiry_interval_secs < 0)) issues.session_expiry = t('settings.brokers.validation.nonNegativeInteger');
    if (hasValue(form.receive_maximum) && (!Number.isInteger(form.receive_maximum) || form.receive_maximum < 1 || form.receive_maximum > 65535)) issues.receive_maximum = t('settings.brokers.validation.receiveMaximum');
    if (hasValue(form.maximum_packet_size) && (!Number.isInteger(form.maximum_packet_size) || form.maximum_packet_size < 1)) issues.maximum_packet_size = t('settings.brokers.validation.maximumPacketSize');
    if (hasValue(form.topic_alias_maximum) && (!Number.isInteger(form.topic_alias_maximum) || form.topic_alias_maximum < 0 || form.topic_alias_maximum > 65535)) issues.topic_alias = t('settings.brokers.validation.topicAliasMaximum');
    if (hasValue(form.will_delay_interval_secs) && (!Number.isInteger(form.will_delay_interval_secs) || form.will_delay_interval_secs < 0)) issues.will_delay = t('settings.brokers.validation.nonNegativeInteger');
    if (hasValue(form.will_message_expiry_interval_secs) && (!Number.isInteger(form.will_message_expiry_interval_secs) || form.will_message_expiry_interval_secs < 0)) issues.will_expiry = t('settings.brokers.validation.nonNegativeInteger');
  }
  return issues;
});
const validationIssues = computed(() => [...new Set(Object.values(fieldErrors.value))]);
const validationMessage = computed(() => attempted.value ? validationIssues.value.join(' · ') : '');

function hasValue<T>(value: T): value is Exclude<T, null | ''> {
  return value !== null && value !== '';
}

function nullableNumber(value: unknown) {
  return hasValue(value) ? Number(value) : null;
}

function fieldInvalid(field: string) {
  return attempted.value && Boolean(fieldErrors.value[field]);
}

async function focusFirstInvalid() {
  await nextTick();
  const target = document.querySelector<HTMLElement>('.broker-editor [aria-invalid="true"]');
  const details = target?.closest('details');
  if (details instanceof HTMLDetailsElement) details.open = true;
  await nextTick();
  target?.focus();
  target?.scrollIntoView({ behavior: 'smooth', block: 'center' });
}

function defaultPort(protocol: BrokerProtocol) {
  return { mqtt: 1883, mqtts: 8883, ws: 8083, wss: 8084 }[protocol];
}

function applyProtocol(protocol: BrokerProtocol) {
  form.protocol = protocol;
  form.port = defaultPort(protocol);
  form.websocket_path = protocol === 'ws' || protocol === 'wss' ? (form.websocket_path || '/mqtt') : null;
}

function applyVersion(version: MqttVersion) {
  form.mqtt_version = version;
  if (version === 'v3_1_1') form.session_expiry_interval_secs = null;
}

function rememberFormState() {
  initialFingerprint.value = JSON.stringify(form);
}

function canDiscardChanges() {
  return !isDirty.value || window.confirm(t('settings.brokers.discardChanges'));
}

function closeEditor() {
  if (canDiscardChanges()) editing.value = false;
}

function scrollToSection(id: string) {
  document.getElementById(id)?.scrollIntoView({ behavior: 'smooth', block: 'start' });
}

onMounted(() => profiles.load());

function startNew() {
  if (editing.value && !canDiscardChanges()) return;
  Object.assign(form, blankForm());
  testResult.value = '';
  testTone.value = 'idle';
  attempted.value = false;
  editing.value = true;
  rememberFormState();
}

function edit(profile: BrokerProfile) {
  const auth = profile.auth?.kind === 'user_password' ? profile.auth : null;
  const hasClientCertificate = Boolean(profile.tls?.client_cert_pem || profile.auth?.kind === 'client_cert');
  Object.assign(form, blankForm(), {
    ...profile,
    auth_mode: auth ? 'user_password' : 'none',
    username: auth?.username ?? '',
    password: auth?.password ?? '',
    tls_mode: hasClientCertificate ? 'mutual_tls' : profile.tls?.ca_pem ? 'custom_ca' : 'system_ca',
    ca_pem: profile.tls?.ca_pem ?? '',
    client_cert_pem: profile.tls?.client_cert_pem ?? (profile.auth?.kind === 'client_cert' ? profile.auth.cert_pem : ''),
    client_key_pem: profile.tls?.client_key_pem ?? (profile.auth?.kind === 'client_cert' ? profile.auth.key_pem : ''),
    insecure_skip_verify: profile.tls?.insecure_skip_verify ?? false,
    alpn_protocols: profile.tls?.alpn_protocols?.join(', ') ?? '',
    session_expiry_interval_secs: profile.mqtt5?.session_expiry_interval_secs ?? null,
    receive_maximum: profile.mqtt5?.receive_maximum ?? null,
    maximum_packet_size: profile.mqtt5?.maximum_packet_size ?? null,
    topic_alias_maximum: profile.mqtt5?.topic_alias_maximum ?? null,
    request_problem_information: profile.mqtt5?.request_problem_information ?? true,
    request_response_information: profile.mqtt5?.request_response_information ?? false,
    user_properties: profile.mqtt5?.user_properties?.map((item) => ({ ...item })) ?? [],
    will_enabled: Boolean(profile.last_will),
    will_topic: profile.last_will?.topic ?? '',
    will_payload: profile.last_will?.payload ?? '',
    will_qos: profile.last_will?.qos ?? 'qos0',
    will_retain: profile.last_will?.retain ?? false,
    will_delay_interval_secs: profile.last_will?.delay_interval_secs ?? null,
    will_message_expiry_interval_secs: profile.last_will?.message_expiry_interval_secs ?? null,
    will_content_type: profile.last_will?.content_type ?? 'text/plain',
  });
  testResult.value = '';
  testTone.value = 'idle';
  attempted.value = false;
  editing.value = true;
  rememberFormState();
}

function clone(profile: BrokerProfile) {
  edit(profile);
  form.id = '';
  form.name = t('settings.brokers.copyName', { name: profile.name || `${profile.host}:${profile.port}` });
}

function payload(): Partial<BrokerProfile> {
  return {
    id: form.id, name: form.name, protocol: form.protocol, mqtt_version: form.mqtt_version,
    host: form.host, port: form.port, websocket_path: form.websocket_path,
    keepalive_secs: form.keepalive_secs, connection_timeout_secs: form.connection_timeout_secs,
    clean_session: form.clean_session,
    auth: form.auth_mode === 'user_password'
      ? { kind: 'user_password', username: form.username, password: form.password }
      : { kind: 'none' },
    tls: isTls.value ? {
      enabled: true,
      ca_pem: form.tls_mode === 'system_ca' ? null : (form.ca_pem || null),
      client_cert_pem: form.tls_mode === 'mutual_tls' ? (form.client_cert_pem || null) : null,
      client_key_pem: form.tls_mode === 'mutual_tls' ? (form.client_key_pem || null) : null,
      server_name: null,
      insecure_skip_verify: form.insecure_skip_verify,
      alpn_protocols: form.alpn_protocols.split(',').map((item) => item.trim()).filter(Boolean),
    } : null,
    last_will: form.will_enabled ? {
      topic: form.will_topic,
      payload: form.will_payload,
      qos: form.will_qos,
      retain: form.will_retain,
      delay_interval_secs: isMqtt5.value ? nullableNumber(form.will_delay_interval_secs) : null,
      message_expiry_interval_secs: isMqtt5.value ? nullableNumber(form.will_message_expiry_interval_secs) : null,
      content_type: isMqtt5.value ? (form.will_content_type || null) : null,
    } : null,
    mqtt5: isMqtt5.value ? {
      session_expiry_interval_secs: nullableNumber(form.session_expiry_interval_secs),
      receive_maximum: nullableNumber(form.receive_maximum),
      maximum_packet_size: nullableNumber(form.maximum_packet_size),
      topic_alias_maximum: nullableNumber(form.topic_alias_maximum),
      request_problem_information: form.request_problem_information,
      request_response_information: form.request_response_information,
      user_properties: form.user_properties.filter((item) => item.key || item.value),
    } : null,
  };
}

async function save(testAfterSave = false) {
  attempted.value = true;
  if (validationIssues.value.length > 0) {
    await focusFirstInvalid();
    return;
  }
  busy.value = true;
  error.value = '';
  try {
    const data = payload();
    const saved = form.id ? await api.updateBroker({ ...data, id: form.id }) : await api.createBroker(data);
    form.id = saved.id;
    attempted.value = false;
    rememberFormState();
    await profiles.load();
    if (testAfterSave) await test(saved.id);
    else editing.value = false;
  } catch (err) {
    error.value = err instanceof Error ? err.message : String(err);
  } finally {
    busy.value = false;
  }
}

async function remove(id: string) {
  if (!window.confirm(t('settings.brokers.confirmDelete'))) return;
  await api.deleteBroker(id);
  await profiles.load();
}

async function test(id?: string) {
  if (!id) { testResult.value = t('settings.brokers.saveBeforeTesting'); return; }
  testingId.value = id;
  testTone.value = 'testing';
  testResult.value = t('settings.brokers.testing');
  try {
    const result = await api.testBroker(id);
    testResult.value = result.ok ? t('settings.brokers.connectedIn', { ms: result.elapsed_ms }) : (result.error ?? t('settings.brokers.connectionFailed'));
    testTone.value = result.ok ? 'success' : 'failed';
    if (result.ok) toast.success(testResult.value);
    else toast.error(testResult.value);
  } catch (err) {
    testResult.value = err instanceof Error ? err.message : String(err);
    testTone.value = 'failed';
    toast.error(testResult.value);
  } finally {
    testingId.value = '';
  }
}

function addUserProperty() {
  form.user_properties.push({ key: '', value: '' });
}

function removeUserProperty(index: number) {
  form.user_properties.splice(index, 1);
}
</script>

<template>
  <section class="page-stack">
    <div class="page-title broker-page-hero" :class="{ 'is-editing': editing }">
      <div class="broker-hero-copy">
        <span class="broker-eyebrow"><RadioTower :size="14" />{{ t('settings.brokers.console') }}</span>
        <h1>{{ t('settings.brokers.title') }}</h1>
        <p>{{ t('settings.brokers.subtitle') }}</p>
        <div class="broker-hero-tags" aria-label="MQTT capabilities">
          <span>MQTT 3.1.1</span><span>MQTT 5.0</span><span>TLS · mTLS</span><span>WS · WSS</span>
        </div>
      </div>
      <div class="broker-hero-side">
        <div class="broker-signal" aria-hidden="true"><i /><i /><i /><Activity :size="18" /></div>
        <button class="primary-action broker-create-action" type="button" @click="startNew"><Plus :size="16" />{{ editing ? t('settings.brokers.resetNew') : t('common.new') }}</button>
      </div>
    </div>
    <AppError :message="error" />

    <section v-if="editing" class="panel profile-editor broker-editor">
      <div class="panel-head split broker-editor-head">
        <div><h2>{{ form.id ? t('settings.brokers.edit') : t('settings.brokers.new') }}</h2><p>{{ t('settings.brokers.editorHint') }}</p></div>
        <div class="broker-editor-meta">
          <span>{{ t(`settings.brokers.versions.${form.mqtt_version}`) }}</span>
          <span>{{ t(`protocol.${form.protocol}`) }}</span>
          <span :data-secure="isTls">{{ isTls ? 'SECURE' : 'TCP' }}</span>
          <span class="editor-dirty" :data-dirty="isDirty">{{ editorState }}</span>
        </div>
        <button class="icon-button" type="button" :aria-label="t('common.close')" @click="closeEditor"><X :size="16" /></button>
      </div>

      <div class="broker-live-endpoint">
        <div class="broker-endpoint-icon"><Server :size="19" /></div>
        <div><span>{{ t('settings.brokers.connectionPreview') }}</span><strong>{{ endpointPreview }}</strong></div>
        <span class="broker-endpoint-security" :data-secure="isTls"><ShieldCheck v-if="isTls" :size="14" /><Activity v-else :size="14" />{{ isTls ? t('settings.brokers.encrypted') : t('settings.brokers.plaintext') }}</span>
      </div>

      <nav class="broker-section-nav" :aria-label="t('settings.brokers.sectionNavigation')">
        <button type="button" @click="scrollToSection('broker-endpoint')"><PlugZap :size="14" />{{ t('settings.brokers.endpoint') }}</button>
        <button type="button" @click="scrollToSection('broker-auth')"><LockKeyhole :size="14" />{{ t('settings.brokers.authentication') }}</button>
        <button v-if="isTls" type="button" @click="scrollToSection('broker-tls')"><ShieldCheck :size="14" />TLS</button>
        <button v-if="isMqtt5" type="button" @click="scrollToSection('broker-mqtt5')"><span>5</span>MQTT 5</button>
        <button type="button" @click="scrollToSection('broker-will')"><MessageSquareWarning :size="14" />{{ t('settings.brokers.lastWill') }}</button>
      </nav>

      <div id="broker-endpoint" class="broker-section broker-scroll-target">
        <div class="broker-section-title"><PlugZap :size="17" /><div><strong>{{ t('settings.brokers.endpoint') }}</strong><span>{{ t('settings.brokers.endpointHint') }}</span></div></div>
        <div class="connection-choice-grid">
          <label class="broker-name-field"><span>{{ t('fields.name') }}</span><input v-model="form.name" class="control" :placeholder="t('settings.brokers.namePlaceholder')" /></label>
          <div class="mqtt-version-field"><span>{{ t('settings.brokers.mqttVersion') }}</span><div class="version-switch"><button v-for="version in versionOptions" :key="version" type="button" :class="{ active: form.mqtt_version === version }" :aria-pressed="form.mqtt_version === version" @click="applyVersion(version)">{{ t(`settings.brokers.versions.${version}`) }}</button></div></div>
        </div>
        <div class="transport-field">
          <span>{{ t('fields.protocol') }}</span>
          <div class="transport-picker">
            <button v-for="protocol in protocolOptions" :key="protocol" type="button" :class="{ active: form.protocol === protocol }" :aria-pressed="form.protocol === protocol" @click="applyProtocol(protocol)"><strong>{{ t(`protocol.${protocol}`) }}</strong><small>{{ t(`settings.brokers.protocolHints.${protocol}`) }}</small></button>
          </div>
        </div>
        <div class="sheet-grid endpoint-fields">
          <label><span>{{ t('fields.host') }}</span><input v-model.trim="form.host" class="control" placeholder="broker.example.com" :aria-invalid="fieldInvalid('host')" /></label>
          <label><span>{{ t('fields.port') }}</span><input v-model.number="form.port" class="control" type="number" min="1" max="65535" :aria-invalid="fieldInvalid('port')" /></label>
          <label v-if="isWebSocket"><span>{{ t('fields.websocketPath') }}</span><input v-model="form.websocket_path" class="control" placeholder="/mqtt" :aria-invalid="fieldInvalid('websocket_path')" /></label>
        </div>
        <details class="broker-advanced-settings">
          <summary><span><strong>{{ t('settings.brokers.advancedConnection') }}</strong><small>{{ t('settings.brokers.advancedConnectionHint') }}</small></span></summary>
          <div class="broker-advanced-body">
            <div class="sheet-grid">
              <label><span>{{ t('settings.brokers.keepalive') }}</span><input v-model.number="form.keepalive_secs" class="control" type="number" min="1" max="3600" :aria-invalid="fieldInvalid('keepalive')" /></label>
              <label><span>{{ t('settings.brokers.connectionTimeout') }}</span><input v-model.number="form.connection_timeout_secs" class="control" type="number" min="1" max="300" :aria-invalid="fieldInvalid('timeout')" /></label>
            </div>
            <p class="field-hint broker-scope-hint">{{ t('settings.brokers.clientIdHint') }}</p>
            <label class="checkbox-row"><input v-model="form.clean_session" type="checkbox" /> {{ isMqtt5 ? t('settings.brokers.cleanStart') : t('settings.brokers.cleanSession') }}</label>
          </div>
        </details>
      </div>

      <div id="broker-auth" class="broker-section broker-scroll-target">
        <div class="broker-section-title"><LockKeyhole :size="17" /><div><strong>{{ t('settings.brokers.authentication') }}</strong><span>{{ t('settings.brokers.authenticationHint') }}</span></div></div>
        <div class="sheet-grid">
          <label><span>{{ t('settings.brokers.authMode') }}</span><select v-model="form.auth_mode" class="control"><option value="none">{{ t('settings.brokers.noAuth') }}</option><option value="user_password">{{ t('settings.brokers.userPassword') }}</option></select></label>
          <template v-if="form.auth_mode === 'user_password'">
            <label><span>{{ t('settings.brokers.username') }}</span><input v-model="form.username" class="control" autocomplete="username" /></label>
            <label><span>{{ t('settings.brokers.password') }}</span><input v-model="form.password" class="control" type="password" autocomplete="new-password" /></label>
          </template>
        </div>
      </div>

      <div v-if="isTls" id="broker-tls" class="broker-section tls-section broker-scroll-target">
        <div class="broker-section-title"><ShieldCheck :size="17" /><div><strong>{{ t('settings.brokers.tls') }}</strong><span>{{ t('settings.brokers.tlsHint') }}</span></div></div>
        <div class="tls-mode-row">
          <label class="tls-mode-field"><span>{{ t('settings.brokers.tlsMode') }}</span><select v-model="form.tls_mode" class="control"><option value="system_ca">{{ t('settings.brokers.tlsModes.systemCa') }}</option><option value="custom_ca">{{ t('settings.brokers.tlsModes.customCa') }}</option><option value="mutual_tls">{{ t('settings.brokers.tlsModes.mutualTls') }}</option></select></label>
          <div class="tls-mode-note" :data-mode="form.tls_mode"><ShieldCheck :size="19" /><div><strong>{{ t(`settings.brokers.tlsModeDetails.${form.tls_mode}.title`) }}</strong><span>{{ t(`settings.brokers.tlsModeDetails.${form.tls_mode}.hint`) }}</span></div></div>
        </div>
        <div v-if="form.tls_mode !== 'system_ca'" class="certificate-grid" :data-columns="form.tls_mode === 'mutual_tls' ? 3 : 1">
          <label><span>{{ t('settings.brokers.caCertificate') }}</span><textarea v-model="form.ca_pem" class="control code-control" rows="7" placeholder="-----BEGIN CERTIFICATE-----" :aria-invalid="fieldInvalid('ca_pem')" /></label>
          <template v-if="form.tls_mode === 'mutual_tls'">
            <label><span>{{ t('settings.brokers.clientCertificate') }}</span><textarea v-model="form.client_cert_pem" class="control code-control" rows="7" placeholder="-----BEGIN CERTIFICATE-----" :aria-invalid="fieldInvalid('client_cert_pem')" /></label>
            <label><span>{{ t('settings.brokers.clientKey') }}</span><textarea v-model="form.client_key_pem" class="control code-control" rows="7" placeholder="-----BEGIN PRIVATE KEY-----" :aria-invalid="fieldInvalid('client_key_pem')" /></label>
          </template>
        </div>
        <div class="sheet-grid compact-grid">
          <label><span>{{ t('settings.brokers.alpn') }}</span><input v-model="form.alpn_protocols" class="control" placeholder="mqtt" /></label>
        </div>
        <label class="checkbox-row danger-check"><input v-model="form.insecure_skip_verify" type="checkbox" /> {{ t('settings.brokers.skipVerify') }}</label>
      </div>

      <div v-if="isMqtt5" id="broker-mqtt5" class="broker-section broker-scroll-target">
        <div class="broker-section-title"><span class="protocol-orb">5</span><div><strong>{{ t('settings.brokers.mqtt5Options') }}</strong><span>{{ t('settings.brokers.mqtt5Hint') }}</span></div></div>
        <div class="sheet-grid">
          <label><span>{{ t('settings.brokers.sessionExpiry') }}</span><input v-model.number="form.session_expiry_interval_secs" class="control" type="number" min="0" :aria-invalid="fieldInvalid('session_expiry')" /></label>
          <label><span>{{ t('settings.brokers.receiveMaximum') }}</span><input v-model.number="form.receive_maximum" class="control" type="number" min="1" max="65535" :aria-invalid="fieldInvalid('receive_maximum')" /></label>
          <label><span>{{ t('settings.brokers.maximumPacketSize') }}</span><input v-model.number="form.maximum_packet_size" class="control" type="number" min="1" :aria-invalid="fieldInvalid('maximum_packet_size')" /></label>
          <label><span>{{ t('settings.brokers.topicAliasMaximum') }}</span><input v-model.number="form.topic_alias_maximum" class="control" type="number" min="0" max="65535" :aria-invalid="fieldInvalid('topic_alias')" /></label>
        </div>
        <div class="option-stack">
          <label class="checkbox-row"><input v-model="form.request_problem_information" type="checkbox" /> {{ t('settings.brokers.problemInformation') }}</label>
          <label class="checkbox-row"><input v-model="form.request_response_information" type="checkbox" /> {{ t('settings.brokers.responseInformation') }}</label>
        </div>
        <div class="property-editor">
          <div class="property-editor-head"><div><strong>{{ t('settings.brokers.userProperties') }}</strong><span>{{ t('settings.brokers.userPropertiesHint') }}</span></div><button class="secondary-action fit" type="button" @click="addUserProperty"><Plus :size="14" />{{ t('common.new') }}</button></div>
          <div v-for="(property, index) in form.user_properties" :key="index" class="property-row">
            <input v-model="property.key" class="control" :placeholder="t('settings.brokers.propertyKey')" />
            <input v-model="property.value" class="control" :placeholder="t('settings.brokers.propertyValue')" />
            <button class="icon-button" type="button" :aria-label="t('common.remove')" @click="removeUserProperty(index)"><Trash2 :size="15" /></button>
          </div>
          <p v-if="form.user_properties.length === 0" class="field-hint">{{ t('settings.brokers.noUserProperties') }}</p>
        </div>
      </div>

      <div id="broker-will" class="broker-section broker-scroll-target">
        <div class="broker-section-title"><MessageSquareWarning :size="17" /><div><strong>{{ t('settings.brokers.lastWill') }}</strong><span>{{ t('settings.brokers.lastWillHint') }}</span></div></div>
        <label class="checkbox-row"><input v-model="form.will_enabled" type="checkbox" /> {{ t('settings.brokers.enableLastWill') }}</label>
        <div v-if="form.will_enabled" class="will-editor">
          <div class="sheet-grid">
            <label><span>{{ t('settings.brokers.willTopic') }}</span><input v-model="form.will_topic" class="control" placeholder="clients/{id}/status" :aria-invalid="fieldInvalid('will_topic')" /></label>
            <label><span>{{ t('settings.brokers.willQos') }}</span><select v-model="form.will_qos" class="control"><option value="qos0">QoS 0</option><option value="qos1">QoS 1</option><option value="qos2">QoS 2</option></select></label>
          </div>
          <label><span>{{ t('settings.brokers.willPayload') }}</span><textarea v-model="form.will_payload" class="control code-control" rows="4" placeholder="{&quot;status&quot;:&quot;offline&quot;}" /></label>
          <label class="checkbox-row"><input v-model="form.will_retain" type="checkbox" /> {{ t('settings.brokers.willRetain') }}</label>
          <div v-if="isMqtt5" class="sheet-grid">
            <label><span>{{ t('settings.brokers.willDelay') }}</span><input v-model.number="form.will_delay_interval_secs" class="control" type="number" min="0" :aria-invalid="fieldInvalid('will_delay')" /></label>
            <label><span>{{ t('settings.brokers.willExpiry') }}</span><input v-model.number="form.will_message_expiry_interval_secs" class="control" type="number" min="0" :aria-invalid="fieldInvalid('will_expiry')" /></label>
            <label><span>{{ t('settings.brokers.contentType') }}</span><input v-model="form.will_content_type" class="control" placeholder="application/json" /></label>
          </div>
        </div>
      </div>

      <div class="broker-actions">
        <AppError class="broker-validation" :message="validationMessage" />
        <button class="primary-action" type="button" :disabled="busy" :aria-busy="busy" @click="save(true)"><PlugZap :size="15" />{{ t('settings.brokers.saveAndTest') }}</button>
        <button class="secondary-action" type="button" :disabled="busy" @click="save(false)"><Save :size="15" />{{ t('settings.brokers.saveOnly') }}</button>
        <button class="secondary-action" type="button" :disabled="busy" @click="closeEditor">{{ t('common.cancel') }}</button>
        <span v-if="testResult" class="status-chip fit" :data-status="testTone === 'success' ? 'completed' : testTone === 'failed' ? 'failed' : 'pending'">{{ testResult }}</span>
      </div>
    </section>

    <section class="panel broker-library">
      <div class="profile-list-toolbar">
        <div><strong>{{ t('settings.brokers.savedProfiles') }}</strong><span>{{ t('settings.brokers.savedProfilesHint', { count: profiles.brokers.length }) }}</span></div>
        <input v-model="query" class="control profile-search" :placeholder="t('settings.brokers.search')" />
      </div>
      <div class="profile-table">
        <article v-for="broker in filteredBrokers" :key="broker.id" class="profile-row">
          <div class="profile-identity"><strong>{{ broker.name || `${broker.host}:${broker.port}` }}</strong><span>{{ t(`settings.brokers.versions.${broker.mqtt_version}`) }} · {{ t(`protocol.${broker.protocol}`) }} · {{ broker.host }}:{{ broker.port }}{{ broker.websocket_path || '' }}</span></div>
          <div class="profile-capabilities">
            <span>{{ broker.clean_session ? t('settings.brokers.clean') : t('settings.brokers.persistent') }}</span>
            <span v-if="broker.auth?.kind === 'user_password'">AUTH</span>
            <span v-if="broker.tls">{{ broker.tls.client_cert_pem ? 'mTLS' : 'TLS' }}</span>
            <span v-if="broker.last_will">WILL</span>
            <span v-if="broker.mqtt5?.user_properties?.length">PROPS {{ broker.mqtt5.user_properties.length }}</span>
          </div>
          <div class="scenario-actions"><button class="secondary-action" type="button" :disabled="Boolean(testingId)" :aria-busy="testingId === broker.id" @click="test(broker.id)"><PlugZap :size="15" />{{ testingId === broker.id ? t('settings.brokers.testing') : t('common.test') }}</button><button class="secondary-action" type="button" @click="clone(broker)"><Copy :size="15" />{{ t('common.copy') }}</button><button class="secondary-action" type="button" @click="edit(broker)"><Edit :size="15" />{{ t('common.edit') }}</button><button class="secondary-action danger" type="button" @click="remove(broker.id)"><Trash2 :size="15" />{{ t('common.delete') }}</button></div>
        </article>
        <div v-if="profiles.brokers.length === 0" class="broker-empty-state" role="status">
          <div class="broker-empty-orbit" aria-hidden="true"><RadioTower :size="25" /><i /><i /></div>
          <div><strong>{{ t('settings.brokers.empty') }}</strong><p>{{ t('settings.brokers.emptyHint') }}</p></div>
          <button class="secondary-action" type="button" @click="startNew"><Plus :size="15" />{{ t('settings.brokers.createFirst') }}</button>
        </div>
        <AppEmpty v-else-if="filteredBrokers.length === 0" :title="t('settings.brokers.noSearchResults')" compact />
      </div>
    </section>
  </section>
</template>
