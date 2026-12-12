<script setup lang="ts">
import { computed } from 'vue';
import { Minus, Plus } from 'lucide-vue-next';

const value = defineModel<number>({ required: true });
const props = withDefaults(defineProps<{
  label: string; unit?: string; scale?: number; min?: number; max?: number; step?: number | 'any'; counter?: boolean;
}>(), { unit: '', min: 1, scale: 1, step: 1, max: 86400000 });
const display = computed({
  get: () => typeof value.value === 'number' ? value.value / props.scale : '',
  set: (n: number | string) => {
    if (n === '') { value.value = 0; return; }
    const v = Number(n) * props.scale;
    value.value = props.scale === 1 ? v : Math.round(v);
  },
});
</script>

<template>
  <label class="bench-field">{{ label }}
    <span v-if="counter" class="counter">
      <button type="button" :disabled="value <= props.min" :aria-label="'− ' + label" @click="value = Math.max(props.min, value - 1)"><Minus :size="15" /></button>
      <input v-model.number="display" type="number" :min="min" :max="max" :step="step" :aria-label="label" required class="control" />
      <button type="button" :disabled="value >= props.max" :aria-label="'+ ' + label" @click="value = Math.min(props.max, value + 1)"><Plus :size="15" /></button>
    </span>
    <span v-else class="unit-input">
      <input v-model.number="display" type="number" :min="min" :max="max" :step="step" required class="control" /><span>{{ unit }}</span>
    </span>
  </label>
</template>
