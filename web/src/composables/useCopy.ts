import { useI18n } from 'vue-i18n';

export function useCopy() {
  const { locale } = useI18n();
  return { tr: (zh: string, en: string) => locale.value.startsWith('zh') ? zh : en };
}
