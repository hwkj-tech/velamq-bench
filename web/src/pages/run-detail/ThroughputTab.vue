<script setup lang="ts">
import { ref, computed } from 'vue';
import { useI18n } from 'vue-i18n';
import { useCopy } from '@/composables/useCopy';
import ThroughputChart from '@/components/charts/ThroughputChart.vue';
import type { Annotation, MetricSnapshot, RunWorkload } from '@/api/types';

const props = defineProps<{ snapshots: MetricSnapshot[]; allSamples: MetricSnapshot[]; workloads: RunWorkload[]; annotations: Annotation[] }>();
const aggregate = ref(true);
const merged = computed(() => aggregate.value || props.workloads.length <= 1);
const { t } = useI18n();
const { tr } = useCopy();
</script>

<template>
  <section class="panel run-tab-panel">
    <div class="panel-head split">
      <h2>{{ t('runDetail.tabs.throughput') }}</h2>
      <div v-if="workloads.length > 1" class="segmented compact">
        <button :class="{ active: aggregate }" type="button" @click="aggregate = true">{{ t('runDetail.throughput.aggregate') }}</button>
        <button :class="{ active: !aggregate }" type="button" @click="aggregate = false">{{ tr('按负载', 'Per workload') }}</button>
      </div>
    </div>
    <ThroughputChart :snapshots="merged ? snapshots : allSamples" :workloads="workloads" :annotations="annotations" :aggregate="merged" height="420px" />
  </section>
</template>
