import { computed, onBeforeUnmount, ref, shallowReactive } from 'vue';
import { api } from '@/api/client';
import type { Annotation, LogLine, MetricSnapshot, Run, RuntimeView } from '@/api/types';
import { alignSamples, aggregateSeries } from '@/components/run/metrics';
import { loadReport, type ReportStats } from './useCompareData';
import { useToast } from './useToast';

export function useRunDetail(runId: string) {
  const run = ref<Run | null>(null);
  const runtime = ref<RuntimeView | null>(null);
  const summary = ref<ReportStats | null>(null);
  const annotations = ref<Annotation[]>([]);
  const logs = ref<LogLine[]>([]);
  const snapshotsByWorkload = shallowReactive<Record<string, MetricSnapshot[]>>({});
  const selected = ref('');
  const loading = ref(false);
  const error = ref('');
  const toast = useToast();
  let source: EventSource | null = null;
  let disposed = false;
  let refreshTimer: ReturnType<typeof setTimeout> | undefined;
  const seenSamples = new Set<string>();
  const status = computed(() => runtime.value?.status ?? run.value?.status ?? 'pending');
  const allSamples = computed(() => Object.values(snapshotsByWorkload).flat());
  const aggregate = computed(() => aggregateSeries(allSamples.value));
  const snapshots = computed(() => selected.value ? snapshotsByWorkload[selected.value] ?? [] : aggregate.value);
  const latest = computed(() => snapshots.value.at(-1) ?? null);
  const workloads = computed(() => run.value?.workloads.filter((w) => !selected.value || selected.value === w.id) ?? []);

  async function load() {
    loading.value = true;
    error.value = '';
    runtime.value = null;
    try {
      const [runData, annotationData] = await Promise.all([api.run(runId), api.annotations(runId)]);
      run.value = runData;
      annotations.value = annotationData;
      if (runData.scenario_id) {
        void api.scenario(runData.scenario_id).then((scenario) => {
          if (run.value && scenario.baseline_run_id === runId) run.value.baseline_of_scenario_id = scenario.id;
        }).catch(() => { /* The original scenario may have been removed. */ });
      }
      if (runData.status === 'running') {
        replaceSnapshots(await api.runSnapshots(runId, 20000));
        if (!disposed) attach();
      } else {
        void api.runtime().then(({ state }) => {
          if (state.run_id === runId) logs.value = state.logs;
        }).catch(() => { /* Only the last local run has in-memory logs. */ });
        await finish();
      }
    } catch (err) {
      error.value = String(err);
    } finally {
      loading.value = false;
    }
  }

  async function finish() {
    detach();
    try {
      const report = await loadReport(runId);
      summary.value = report.stats;
      replaceSnapshots(report.snapshots);
    } catch (err) {
      error.value = String(err);
    }
  }

  function replaceSnapshots(snapshotData: MetricSnapshot[]) {
    seenSamples.clear();
    const byWorkload: Record<string, MetricSnapshot[]> = {};
    for (const snapshot of alignSamples(snapshotData)) {
      const key = snapshot.run_workload_id ?? 'aggregate';
      (byWorkload[key] ??= []).push(snapshot);
      seenSamples.add(key + snapshot.ts);
    }
    for (const key of Object.keys(snapshotsByWorkload)) delete snapshotsByWorkload[key];
    Object.assign(snapshotsByWorkload, byWorkload);
  }

  function appendSnapshot(snapshot: MetricSnapshot) {
    const key = snapshot.run_workload_id ?? 'aggregate';
    if (seenSamples.has(key + snapshot.ts)) return;
    seenSamples.add(key + snapshot.ts);
    snapshotsByWorkload[key] = [...(snapshotsByWorkload[key] ?? []), snapshot];
  }

  function attach() {
    detach();
    const since = aggregate.value.at(-1)?.elapsed_ms ?? 0;
    source = new EventSource(`/api/v2/runs/${runId}/events?since_ms=${Math.max(0, since - 1000)}`);
    source.addEventListener('run_state', (event) => {
      const { run: state } = JSON.parse(event.data) as { run: RuntimeView };
      runtime.value = state;
      if (state.logs?.length && !logs.value.length) logs.value = state.logs;
      if (state.latest) appendSnapshot(state.latest);
      if (run.value && ['completed', 'failed', 'stopped'].includes(state.status)) {
        run.value = { ...run.value, status: state.status as Run['status'], stopped_at: state.stopped_at ?? null };
        void finish();
      }
    });
    source.addEventListener('workload_metric', (event) => {
      appendSnapshot(JSON.parse(event.data).snapshot);
    });
    source.addEventListener('workload_log', (event) => {
      const { log } = JSON.parse(event.data) as { log: LogLine };
      if (!logs.value.some((row) => row.ts === log.ts && row.message === log.message)) {
        logs.value = [...logs.value.slice(-999), log];
      }
    });
    source.addEventListener('annotation', (event) => {
      upsertAnnotation(JSON.parse(event.data).annotation);
    });
    source.addEventListener('lagged', reconnect);
    source.onerror = reconnect;
  }

  function reconnect() {
    detach();
    refreshTimer = setTimeout(() => {
      if (!disposed) void load();
    }, 2000);
  }

  function detach() {
    clearTimeout(refreshTimer);
    source?.close();
    source = null;
  }

  async function stop() {
    try {
      const state = await api.stopRun(runId);
      if (run.value?.status === 'running') runtime.value = state;
    } catch (err) {
      toast.error(String(err));
    }
  }

  function upsertAnnotation(annotation: Annotation) {
    annotations.value = [...annotations.value.filter((item) => item.id !== annotation.id), annotation];
  }

  async function addAnnotation(input: { title: string; detail: string; ts?: string }) {
    try {
      upsertAnnotation(await api.createAnnotation(runId, {
        id: '',
        run_id: runId,
        run_workload_id: null,
        ts: input.ts ?? new Date().toISOString(),
        category: 'manual',
        title: input.title,
        detail: input.detail,
      }));
    } catch (err) {
      toast.error(String(err));
    }
  }

  onBeforeUnmount(() => {
    disposed = true;
    detach();
  });

  return {
    run, annotations, logs, snapshotsByWorkload, snapshots, allSamples, aggregate, selected, workloads,
    summary, latest, status, loading, error, load, stop, addAnnotation,
  };
}
