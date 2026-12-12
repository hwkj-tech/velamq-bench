<script setup lang="ts">
import { computed, ref } from 'vue';
import { useI18n } from 'vue-i18n';
import { Gauge } from 'lucide-vue-next';
import type { Workload } from '@/api/types';
import { useCopy } from '@/composables/useCopy';
import NumberField from './NumberField.vue';
import LoadPreview from './LoadPreview.vue';
import ShapeEditor from './ShapeEditor.vue';

const props = defineProps<{ workload: Workload }>();
const job = computed(() => props.workload);
const { t } = useI18n();
const { tr } = useCopy();
const load = computed(() => job.value.load);
const connect = ref(false);
const connections = computed(() => ['sub','conn'].includes(job.value.kind) || (job.value.kind === 'pub' && connect.value));
const shape = computed({
  get: () => connections.value ? load.value.connect_shape : load.value.message_shape,
  set: (s) => { load.value[connections.value ? 'connect_shape' : 'message_shape'] = s; },
});
const unit = computed(() => connections.value ? 'conn/s' : job.value.kind === 'http' ? 'RPS' : 'msg/s');
const binding = computed({
  get: () => job.value.bind_interfaces.join(', '),
  set: (text: string) => { job.value.bind_interfaces = text.split(',').map(v => v.trim()).filter(Boolean); },
});
</script>

<template>
  <section class="panel bench-card load-card">
    <div class="panel-heading">
      <h2><Gauge :size="20" />{{ tr('负载配置', 'Load profile') }}</h2>
      <select v-if="!connections" v-model="load.message_rate_scope" class="sub-select" :aria-label="tr('速率范围', 'Rate scope')">
        <option value="cluster_total">{{ tr('总速率', 'Total rate') }}</option>
        <option value="per_client">{{ tr('每客户端速率', 'Per client') }}</option>
      </select>
    </div>
    <div class="bench-pair">
      <NumberField v-model="job.clients" :label="job.request ? tr('并发用户数', 'Concurrent users') : t('fields.clients')" :max="100000" counter />
      <NumberField v-model="load.total_duration_ms" :label="tr('压测时长', 'Duration')" unit="s" :scale="1000" :min=".001" :step=".001" :max="604800" />
    </div>
    <div class="bench-field">
      <div v-if="job.kind === 'pub'" class="request-tabs">
        <button type="button" :aria-pressed="!connect" @click="connect = false">{{ t('builder.messageProfile') }}</button>
        <button type="button" :aria-pressed="connect" @click="connect = true">{{ t('builder.connectProfile') }}</button>
      </div>
      <span v-else>{{ connections ? t('builder.connectProfile') : tr('负载模式', 'Load pattern') }}</span>
      <ShapeEditor v-model="shape" :duration="load.total_duration_ms" :unit="unit" />
    </div>
    <LoadPreview :shape="shape" :duration="load.total_duration_ms" :connections="connections" :multiplier="!connections && load.message_rate_scope === 'per_client' ? job.clients : 1" :unit="unit" />
    <details v-if="!job.request" class="advanced">
      <summary>{{ tr('客户端与网络', 'Client and network') }}</summary>
      <div class="sheet-grid">
        <label>{{ t('fields.clientId') }}<input v-model="job.client_id_template" required class="control" /></label>
        <NumberField v-model="job.start_number" :label="tr('起始编号', 'Start number')" :min="0" />
        <NumberField v-model="job.sample_interval_ms" :label="tr('采样间隔', 'Sample interval')" unit="ms" :max="60000" />
        <label>{{ t('builder.nicBind') }}
          <select v-model="job.network_bind_mode" class="control">
            <option value="system">{{ t('bind.system') }}</option>
            <option value="auto_random">{{ t('bind.autoRandom') }}</option>
            <option value="auto_round_robin">{{ t('bind.autoRoundRobin') }}</option>
            <option value="manual_random">{{ t('bind.manualRandom') }}</option>
            <option value="manual_round_robin">{{ t('bind.manualRoundRobin') }}</option>
          </select>
        </label>
        <label v-if="job.network_bind_mode.startsWith('manual')">{{ t('builder.bindInterfaces') }}
          <input v-model.lazy="binding" required class="control" placeholder="en0, en1" />
        </label>
      </div>
    </details>
  </section>
</template>
