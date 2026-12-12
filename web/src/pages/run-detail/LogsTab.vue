<script setup lang="ts">
import { computed, ref } from 'vue';
import AppEmpty from '@/components/feedback/AppEmpty.vue';
import { useCopy } from '@/composables/useCopy';
import { useI18n } from 'vue-i18n';
import type { LogLine } from '@/api/types';

const props = defineProps<{ logs: LogLine[] }>();
const level = ref('all');
const query = ref('');
const frozen = ref<LogLine[] | null>(null);
const { tr } = useCopy();
const { t } = useI18n();

const filtered = computed(() => {
  return (frozen.value ?? props.logs)
    .filter((log) => level.value === 'all' || log.level === level.value)
    .filter((log) => log.message.toLowerCase().includes(query.value.toLowerCase()))
    .slice(-500);
});
</script>

<template>
  <section class="panel run-tab-panel">
    <div class="logs-toolbar">
      <select v-model="level" class="control compact" :aria-label="tr('日志级别', 'Log level')">
        <option value="all">{{ t('runDetail.logLevels.all') }}</option>
        <option value="info">{{ t('runDetail.logLevels.info') }}</option>
        <option value="warn">{{ t('runDetail.logLevels.warn') }}</option>
        <option value="error">{{ t('runDetail.logLevels.error') }}</option>
      </select>
      <input v-model="query" :aria-label="t('runDetail.searchLogs')" class="control" :placeholder="t('runDetail.searchLogs')" />
      <button class="secondary-action" type="button" @click="frozen = frozen ? null : [...logs]">{{ frozen ? t('runDetail.resume') : t('runDetail.pause') }}</button>
    </div>
    <AppEmpty
      v-if="!filtered.length"
      :title="logs.length ? tr('没有匹配的日志', 'No matching logs') : tr('暂无可用日志', 'No logs available')"
      :hint="logs.length ? '' : tr('日志仅在服务内存中保留最近一次运行的记录。', 'Only logs from the latest run are retained in memory.')"
    />
    <div v-else class="log-list">
      <div v-for="log in filtered" :key="`${log.ts}-${log.message}`" class="log-row">
        <span class="run-chip">{{ log.level }}</span>
        <span>{{ new Date(log.ts).toLocaleTimeString() }}</span>
        <code>{{ log.message }}</code>
      </div>
    </div>
  </section>
</template>
