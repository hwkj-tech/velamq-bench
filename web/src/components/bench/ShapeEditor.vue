<script setup lang="ts">
import { useI18n } from 'vue-i18n';
import { Plus, Trash2 } from 'lucide-vue-next';
import type { LoadShape } from '@/api/types';
import { useCopy } from '@/composables/useCopy';
import { shapePreset } from './draft';
import NumberField from './NumberField.vue';

const { tr } = useCopy();
const { t } = useI18n();
const shape = defineModel<LoadShape>({ required: true });
const props = defineProps<{ duration: number; unit: string }>();
const shapes = [
  ['flat', 'M1 9H23'], ['ramp', 'M1 14L16 4H23'], ['step', 'M1 14H8V9H16V4H23'],
  ['spike', 'M1 13H7L11 2L15 13H23'], ['soak', 'M1 14V5H18V14H23'],
] as const;
function setShape(kind: LoadShape['shape']) {
  if (shape.value.shape !== kind) shape.value = shapePreset(kind, Math.max(1000, props.duration));
}
</script>

<template>
  <div class="shape-options">
    <button v-for="[kind, path] in shapes" :key="kind" type="button" :aria-pressed="shape.shape === kind" @click="setShape(kind)">
      <svg viewBox="0 0 24 18" width="22" height="18" aria-hidden="true"><path :d="path" stroke="currentColor" stroke-width="2" stroke-linejoin="round" fill="none" /></svg>
      {{ t(`loadShape.${kind}`) }}
    </button>
  </div>
  <div class="shape-fields" :class="{ ramp: shape.shape === 'ramp' }">
    <template v-if="shape.shape === 'flat' || shape.shape === 'soak'">
      <NumberField v-model="shape.rate" :label="tr('目标速率', 'Target rate')" :unit="unit" :min=".001" step="any" />
      <NumberField v-if="shape.shape === 'soak'" v-model="shape.duration_ms" :label="tr('持续发压时间', 'Active time')" unit="s" :scale="1000" :min=".001" :step=".001" />
    </template>
    <template v-else-if="shape.shape === 'ramp'">
      <NumberField v-model="shape.from" :label="tr('起始速率', 'Start rate')" :unit="unit" :min="0" step="any" />
      <NumberField v-model="shape.to" :label="tr('目标速率', 'Target rate')" :unit="unit" :min="0" step="any" />
      <NumberField v-model="shape.duration_ms" :label="tr('爬坡时间', 'Ramp time')" unit="s" :scale="1000" :min=".001" :step=".001" />
    </template>
    <template v-else-if="shape.shape === 'spike'">
      <NumberField v-model="shape.baseline" :label="t('fields.baseline')" :unit="unit" :min="0" step="any" />
      <NumberField v-model="shape.peak" :label="t('fields.peak')" :unit="unit" :min=".001" step="any" />
      <NumberField v-model="shape.peak_duration_ms" :label="tr('峰值时间', 'Peak time')" unit="s" :scale="1000" :min=".001" :step=".001" :max="shape.period_ms / 1000" />
      <NumberField v-model="shape.period_ms" :label="tr('周期', 'Period')" unit="s" :scale="1000" :min=".001" :step=".001" />
    </template>
    <template v-else>
      <div v-for="(stage, i) in shape.stages" :key="i" class="step-fields">
        <NumberField v-model="stage.rate" :label="tr('阶段速率 ', 'Rate ') + (i+1)" :unit="unit" :min="0" step="any" />
        <NumberField v-model="stage.duration_ms" :label="tr('阶段时长', 'Step time')" unit="s" :scale="1000" :min=".001" :step=".001" />
        <button class="bare" type="button" :disabled="shape.stages.length === 1" :title="t('a11y.removeStep')" @click="shape.stages.splice(i,1)"><Trash2 :size="15" /></button>
      </div>
      <button class="text-action fit" type="button" @click="shape.stages.push({ rate: 100, duration_ms: 10000 })"><Plus :size="14" />{{ t('builder.addStep') }}</button>
      <p class="hint full-row">{{ tr('按总时长结束，最后一档速率保持至压测结束。', 'The final rate is held until the test duration ends.') }}</p>
    </template>
  </div>
</template>
