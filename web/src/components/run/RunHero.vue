<script setup lang="ts">
import { Clock3, FileDown, Flag, Square, Timer, MessageSquarePlus } from 'lucide-vue-next';
import { ref } from 'vue';
import { useI18n } from 'vue-i18n';
import { useCopy } from '@/composables/useCopy';
import { durationLabel, runProtocols } from './metrics';
import type { Run } from '@/api/types';

const { t } = useI18n();
const { tr } = useCopy();
const exportFormat = ref<'svg' | 'pdf' | 'csv' | 'zip'>('pdf');

defineProps<{
  run: Run;
  status: string;
  durationMs: number;
  canMarkBaseline?: boolean;
  isBaseline?: boolean;
}>();

defineEmits<{
  stop: [];
  addAnnotation: [];
  markBaseline: [];
  exportChart: [format: 'svg' | 'pdf' | 'csv' | 'zip'];
}>();
</script>

<template>
  <section class="result-header">
    <div class="result-info">
      <div class="result-name">
        <h1>{{ run.name || t('runDetail.title') }}</h1>
        <span class="status-chip" :data-status="status">
          {{ status === 'stopping' ? tr('停止中', 'Stopping') : status === 'starting' ? tr('启动中', 'Starting') : t(`status.${status}`) }}
        </span>
      </div>
      <div class="result-meta">
        <strong>{{ runProtocols(run).join(' + ') }}</strong>
        <span><Clock3 :size="14" /> {{ new Date(run.started_at).toLocaleString() }}</span>
        <span><Timer :size="15" /> {{ durationLabel(durationMs) }}</span>
        <span>{{ tr(`${run.workloads.length} 个负载`, `${run.workloads.length} workloads`) }}</span>
      </div>
      <p v-if="run.description">{{ run.description }}</p>
    </div>
    <div class="result-actions">
      <button class="secondary-action" type="button" @click="$emit('addAnnotation')">
        <MessageSquarePlus :size="15" />{{ t('runDetail.addNote') }}
      </button>
      <button v-if="canMarkBaseline" class="secondary-action" type="button" :aria-pressed="isBaseline" @click="$emit('markBaseline')">
        <Flag :size="15" />{{ isBaseline ? tr('取消基线', 'Clear baseline') : t('runDetail.markBaseline') }}
      </button>
      <div class="export-box">
        <select v-model="exportFormat" class="control export-format" :aria-label="t('runDetail.exportFormat')">
          <option value="pdf">{{ t('runDetail.exportPdf') }}</option>
          <option value="svg">{{ t('runDetail.exportSvg') }}</option>
          <option value="csv">{{ t('runDetail.exportCsv') }}</option>
          <option value="zip">{{ tr('ZIP 数据包', 'ZIP bundle') }}</option>
        </select>
        <button class="primary-action" type="button" @click="$emit('exportChart', exportFormat)">
          <FileDown :size="15" />{{ tr('导出', 'Export') }}
        </button>
      </div>
      <button v-if="status === 'running'" class="secondary-action danger" type="button" @click="$emit('stop')">
        <Square :size="14" fill="currentColor" />{{ t('runDetail.stop') }}
      </button>
    </div>
  </section>
</template>

<style scoped>
.result-header, .result-name, .result-meta, .result-meta span, .result-actions, .export-box {
  display: flex;
  align-items: center;
  gap: 10px;
  flex-wrap: wrap;
}
.result-header { justify-content: space-between; gap: 16px; }
.result-info { min-width: 0; overflow-wrap: anywhere; }
.result-name h1 { margin: 0; font-size: 1.6rem; letter-spacing: -.02em; }
.result-meta { margin-top: 9px; color: var(--fg-muted); font-size: .84rem; gap: 8px 18px; }
.result-meta span { gap: 5px; }
.result-meta strong, .result-actions [aria-pressed="true"] { color: var(--accent-primary); }
.result-info p { margin: 8px 0 0; color: var(--fg-muted); }
.export-box { gap: 0; }
.export-box select { border-radius: 8px 0 0 8px; height: 38px; width: 126px; }
.export-box button { border-radius: 0 8px 8px 0; }
</style>
