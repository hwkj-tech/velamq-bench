<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref, watch } from 'vue';
import { useI18n } from 'vue-i18n';
import { useRoute } from 'vue-router';
import { Gauge, Layers3, History, LayoutGrid, Settings2, Languages, Sun, Moon, ChevronRight } from 'lucide-vue-next';
import AppToast from '@/components/feedback/AppToast.vue';
import { useRuntimeStore } from '@/stores/runtime';
import { useUIStore } from '@/stores/ui';
import { useCopy } from '@/composables/useCopy';

const { t, locale } = useI18n();
const { tr } = useCopy();
const ui = useUIStore();
const route = useRoute();
const runtime = useRuntimeStore();
const connected = ref<boolean | null>(null);
const links = computed(() => [
  { to: '/dashboard', icon: Gauge, label: tr('压测工作台', 'Workbench') },
  { to: '/scenarios', icon: Layers3, label: tr('场景管理', 'Scenarios') },
  { to: '/runs', icon: History, label: t('nav.runs') },
  { to: '/templates', icon: LayoutGrid, label: tr('模板库', 'Templates') },
  { to: '/settings', icon: Settings2, label: tr('设置', 'Settings') },
]);

let timer: number;
let syncing = false;
async function syncEngine() {
  if (syncing || document.hidden) return;
  syncing = true;
  try {
    const previous = runtime.activeRunId;
    await runtime.load();
    connected.value = true;
    if (!runtime.activeRunId) runtime.detach();
    else if (runtime.activeRunId !== previous) runtime.attach(runtime.activeRunId);
  } catch {
    connected.value = false;
  } finally {
    syncing = false;
  }
}

watch(locale, (lang) => {
  localStorage.setItem('velamq.lang', lang);
  document.documentElement.lang = lang;
}, { immediate: true });
watch(() => route.path, syncEngine);
onMounted(() => {
  void syncEngine();
  timer = window.setInterval(syncEngine, 10000);
  document.addEventListener('visibilitychange', syncEngine);
});
onBeforeUnmount(() => {
  clearInterval(timer);
  document.removeEventListener('visibilitychange', syncEngine);
  runtime.detach();
});
</script>

<template>
  <div class="app-shell" :data-theme="ui.resolvedTheme">
    <header class="masthead">
      <div class="masthead-inner">
        <RouterLink class="brand" to="/dashboard"><img src="/vela.svg" alt="" />VelaMQ <span>Bench</span></RouterLink>
        <nav :aria-label="t('a11y.primaryNavigation')">
          <RouterLink v-for="link in links" :key="link.to" :to="link.to" :class="{ selected: route.path.startsWith(link.to) }">
            <component :is="link.icon" :size="17" />{{ link.label }}
          </RouterLink>
        </nav>
        <div class="utilities">
          <RouterLink v-if="runtime.activeRunId && connected" class="engine" :to="'/runs/' + runtime.activeRunId">
            <i />{{ t('status.running') }}<ChevronRight :size="14" />
          </RouterLink>
          <span v-else class="engine" :class="{ offline: !connected }">
            <i />{{ connected === null ? tr('连接中', 'Connecting') : connected ? tr('引擎在线', 'Engine online') : tr('引擎离线', 'Offline') }}
          </span>
          <button class="bare" type="button" :title="locale === 'en' ? '简体中文' : 'English'" @click="locale = locale === 'en' ? 'zh-CN' : 'en'"><Languages :size="19" /></button>
          <button class="bare" type="button" :title="t('app.theme')" @click="ui.toggleTheme"><component :is="ui.isDark ? Sun : Moon" :size="19" /></button>
        </div>
      </div>
    </header>
    <main class="workspace">
      <RouterView v-slot="{ Component }">
        <KeepAlive include="Dashboard">
          <component :is="Component" :key="route.matched[0]?.path + String(route.params.id ?? '')" />
        </KeepAlive>
      </RouterView>
    </main>
    <AppToast />
  </div>
</template>
