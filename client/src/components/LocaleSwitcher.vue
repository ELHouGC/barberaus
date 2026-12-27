<script setup lang="ts">
import { computed } from 'vue'
import { useI18n } from 'vue-i18n'
import { setLocale, SUPPORTED_LOCALES, type Locale } from '@/i18n'

const { locale } = useI18n({ useScope: 'global' })

const languageLabels: Record<Locale, string> = {
  en: 'Language',
  fr: 'Langue',
  ar: 'اللغة',
}

// vue-i18n types the Composer locale as string; narrow it to our registered
// locale union before indexing the exhaustive label map.
const languageLabel = computed(() =>
  SUPPORTED_LOCALES.includes(locale.value as Locale)
    ? languageLabels[locale.value as Locale]
    : languageLabels.en,
)

function changeLocale(event: Event) {
  const selected = (event.target as HTMLSelectElement).value
  if (SUPPORTED_LOCALES.includes(selected as Locale)) {
    setLocale(selected as Locale)
  }
}
</script>

<template>
  <label class="inline-flex items-center rounded-full border border-border-subtle bg-app-surface">
    <select
      :value="locale"
      :aria-label="languageLabel"
      dir="ltr"
      class="min-h-9 max-w-28 cursor-pointer rounded-full bg-transparent px-3 text-xs font-semibold text-tx-primary outline-none focus-visible:ring-2 focus-visible:ring-brand"
      @change="changeLocale"
    >
      <option value="en" lang="en">English</option>
      <option value="fr" lang="fr">Français</option>
      <option value="ar" lang="ar">العربية</option>
    </select>
  </label>
</template>
