<script setup lang="ts">
import { computed } from 'vue';
import AppEmpty from '@/components/feedback/AppEmpty.vue';
import { useCopy } from '@/composables/useCopy';
import { useI18n } from 'vue-i18n';
import ErrorChart from '@/components/charts/ErrorChart.vue';
import type { LogLine, MetricSnapshot } from '@/api/types';

const props = defineProps<{ filtered: boolean; snapshots: MetricSnapshot[]; logs: LogLine[]; latest: MetricSnapshot | null }>();
const { t } = useI18n();
const { tr } = useCopy();
const recent = computed(() => props.logs.filter((log) => log.level === 'error' || log.level === 'warn').slice(-50));
</script>

<template>
  <section class="run-tab-grid">
    <div class="kpi-strip">
      <article class="kpi-card">
        <span>{{ t('runDetail.tabs.errors') }}</span>
        <strong>{{ latest?.errors ?? 0 }} {{ t('runDetail.units.events') }}</strong>
      </article>
      <article class="kpi-card">
        <span>{{ tr('最近采样错误速率', 'Latest error rate') }}</span>
        <strong>{{ (latest?.error_rate ?? 0).toFixed(2) }} {{ t('runDetail.units.eventsPerSecond') }}</strong>
      </article>
    </div>
    <section class="panel">
      <div class="panel-head"><h2>{{ t('runDetail.errorTrend') }}</h2></div>
      <ErrorChart :snapshots="snapshots" height="360px" />
    </section>
    <section class="panel">
      <div class="panel-head"><h2>{{ t('runDetail.recentErrors') }}</h2></div>
      <p v-if="filtered">{{ tr('下方日志涵盖整个运行。', 'Logs below cover the entire run.') }}</p>
      <AppEmpty v-if="!recent.length" :title="tr('暂无可用的警告或错误日志', 'No warning or error logs available')" compact />
      <div v-else class="log-list">
        <div v-for="log in recent" :key="`${log.ts}-${log.message}`" class="log-row">
          <span class="run-chip">{{ log.level }}</span>
          <span>{{ new Date(log.ts).toLocaleTimeString() }}</span>
          <code>{{ log.message }}</code>
        </div>
      </div>
    </section>
  </section>
</template>
