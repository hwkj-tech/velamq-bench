<script setup lang="ts">
import { ref } from 'vue';
import { useCopy } from '@/composables/useCopy';
import { protocol, workloadConfig, workloadName } from '@/components/run/metrics';
import type { Run, RunWorkload } from '@/api/types';

defineProps<{ run: Run | null }>();
const { tr } = useCopy();
const reveal = ref(false);

function parseConfig(workload: RunWorkload) {
  const config = workloadConfig(workload);
  if (config.request && !reveal.value) {
    const req = config.request;
    req.body = req.body ? '••••' : '';
    for (const key of Object.keys(req.headers ?? {})) req.headers[key] = '••••';
    try {
      const url = new URL(req.url);
      req.url = url.origin + url.pathname + (url.search ? '?••••' : '');
    } catch {
      req.url = '••••';
    }
  }
  return JSON.stringify(config, null, 2);
}
</script>

<template>
  <section class="panel run-tab-panel">
    <div class="panel-head split">
      <h2>{{ tr('运行配置快照', 'Configuration snapshot') }}</h2>
      <label v-if="run?.workloads.some((w) => w.kind === 'http' || w.kind === 'websocket')">
        <input v-model="reveal" type="checkbox" />
        {{ tr('显示请求参数、请求头和正文', 'Reveal query, headers and body') }}
      </label>
    </div>
    <div class="config-list">
      <details v-for="workload in run?.workloads ?? []" :key="workload.id" open>
        <summary>{{ protocol(workload.kind) }} · {{ workloadName(workload) }}</summary>
        <pre>{{ parseConfig(workload) }}</pre>
      </details>
    </div>
  </section>
</template>

<style scoped>
label { display: flex; align-items: center; gap: 8px; font-size: 13px; color: var(--fg-muted); }
details { min-width: 0; }
summary { cursor: pointer; font-weight: 600; overflow-wrap: anywhere; }
pre { overflow-wrap: anywhere; font-size: 13px; }
</style>
