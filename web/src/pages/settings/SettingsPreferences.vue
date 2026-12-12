<script setup lang="ts">
import { computed, ref } from 'vue';
import { useI18n } from 'vue-i18n';
import { useUIStore, type ThemeChoice } from '@/stores/ui';
import { useToast } from '@/composables/useToast';
import { useCopy } from '@/composables/useCopy';
import { readThreshold } from '@/components/compare/thresholds';

const ui = useUIStore();
const { locale, t } = useI18n();
const toast = useToast();
const { tr } = useCopy();
const p95Threshold = ref(readThreshold('p95'));
const p99Threshold = ref(readThreshold('p99'));
const rateThreshold = ref(readThreshold('rate'));
const errorThreshold = ref(readThreshold('error'));
const themeChoice = computed({
  get: () => ui.theme,
  set: (value: string) => {
    ui.setTheme(value as ThemeChoice);
  },
});

function save() {
  localStorage.setItem('velamq.lang', locale.value);
  localStorage.setItem('velamq.threshold.p95', String(p95Threshold.value));
  localStorage.setItem('velamq.threshold.p99', String(p99Threshold.value));
  localStorage.setItem('velamq.threshold.rate', String(rateThreshold.value));
  localStorage.setItem('velamq.threshold.error', String(errorThreshold.value));
  toast.success(tr('偏好设置已保存', 'Preferences saved'));
}
</script>

<template>
  <form class="page-stack" @submit.prevent="save">
    <div class="page-title">
      <div>
        <h1>{{ t('settings.preferences.title') }}</h1>
        <p>{{ t('settings.preferences.subtitle') }}</p>
      </div>
      <button class="primary-action" type="submit">{{ t('common.save') }}</button>
    </div>

    <section class="panel profile-editor">
      <div class="sheet-grid">
        <label>
          <span>{{ t('settings.preferences.language') }}</span>
          <select v-model="locale" class="control">
            <option value="en">{{ t('settings.preferences.english') }}</option>
            <option value="zh-CN">{{ t('settings.preferences.chinese') }}</option>
          </select>
        </label>
        <label>
          <span>{{ t('settings.preferences.theme') }}</span>
          <select v-model="themeChoice" class="control">
            <option value="light">{{ t('settings.preferences.light') }}</option>
            <option value="dark">{{ t('settings.preferences.dark') }}</option>
            <option value="system">{{ t('settings.preferences.system') }}</option>
          </select>
        </label>
      </div>
    </section>

    <section class="panel profile-editor">
      <div class="panel-head"><h2>{{ t('settings.preferences.thresholds') }}</h2></div>
      <div class="sheet-grid">
        <label><span>{{ t('settings.preferences.p95') }}</span><input v-model.number="p95Threshold" class="control" type="number" min="1" step="any" required /></label>
        <label><span>{{ t('settings.preferences.p99') }}</span><input v-model.number="p99Threshold" class="control" type="number" min="1" step="any" required /></label>
        <label><span>{{ t('settings.preferences.rate') }}</span><input v-model.number="rateThreshold" class="control" type="number" min="1" step="any" required /></label>
        <label><span>{{ t('settings.preferences.error') }}</span><input v-model.number="errorThreshold" class="control" type="number" min="0" step="any" required /></label>
      </div>
    </section>
  </form>
</template>
