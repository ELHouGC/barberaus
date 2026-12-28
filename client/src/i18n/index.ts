// src/i18n/index.ts
import { watch } from 'vue'
import { createI18n } from 'vue-i18n'
import en from './locales/en'
import fr from './locales/fr'
import ar from './locales/ar'

// Single source of truth for supported locales.
export const SUPPORTED_LOCALES = ['en', 'fr', 'ar'] as const
export type Locale = (typeof SUPPORTED_LOCALES)[number]
export const DEFAULT_LOCALE: Locale = 'en'

export type MessageSchema = typeof en

const STORAGE_KEY = 'locale'

const isLocale = (value: string | null | undefined): value is Locale =>
  SUPPORTED_LOCALES.some((locale) => locale === value)

const normalizeLocale = (value: string | null | undefined): Locale | null => {
  const language = value?.trim().toLowerCase().split(/[-_]/, 1)[0]
  return language && isLocale(language) ? language : null
}

const detectLocale = (): Locale => {
  try {
    const saved = normalizeLocale(localStorage.getItem(STORAGE_KEY))
    if (saved) return saved
  } catch {
    // Storage may be unavailable in restricted WebView contexts; use browser detection.
  }

  const browserLanguages =
    typeof navigator === 'undefined'
      ? []
      : [...(navigator.languages ?? []), navigator.language]

  for (const candidate of browserLanguages) {
    const detected = normalizeLocale(candidate)
    if (detected) return detected
  }

  return DEFAULT_LOCALE
}

const i18n = createI18n<[MessageSchema], Locale, false>({
  legacy: false,
  locale: detectLocale(),
  fallbackLocale: DEFAULT_LOCALE,
  messages: { en, fr, ar },
})

const syncDocumentLocale = (locale: Locale) => {
  if (typeof document === 'undefined') return
  document.documentElement.lang = locale
  document.documentElement.dir = locale === 'ar' ? 'rtl' : 'ltr'
}

// Keep the document direction synchronized with every global locale change,
// including changes made by code outside the language selector.
watch(i18n.global.locale, syncDocumentLocale, { immediate: true })

export const setLocale = (locale: Locale): void => {
  try {
    localStorage.setItem(STORAGE_KEY, locale)
  } catch {
    // The in-memory locale still changes when persistence is unavailable.
  }
  i18n.global.locale.value = locale
}

export default i18n
