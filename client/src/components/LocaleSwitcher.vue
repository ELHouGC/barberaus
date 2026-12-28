<script setup lang="ts">
import { computed, nextTick, onBeforeUnmount, ref } from 'vue'
import { useI18n } from 'vue-i18n'
import { setLocale, SUPPORTED_LOCALES, type Locale } from '@/i18n'

interface LocaleOption {
  value: Locale
  label: string
  direction: 'ltr' | 'rtl'
}

const languageOptions: LocaleOption[] = [
  { value: 'en', label: 'English', direction: 'ltr' },
  { value: 'fr', label: 'Français', direction: 'ltr' },
  { value: 'ar', label: 'العربية', direction: 'rtl' },
]

const languageLabels: Record<Locale, string> = {
  en: 'Language',
  fr: 'Langue',
  ar: 'اللغة',
}

const closeLabels: Record<Locale, string> = {
  en: 'Close',
  fr: 'Fermer',
  ar: 'إغلاق',
}

const { locale } = useI18n({ useScope: 'global' })

const currentLocale = computed<Locale>(() =>
  SUPPORTED_LOCALES.includes(locale.value as Locale)
    ? (locale.value as Locale)
    : 'en',
)

const currentLanguage = computed(
  () => languageOptions.find((option) => option.value === currentLocale.value) ?? languageOptions[0]!,
)

const currentIndex = computed(() =>
  Math.max(0, languageOptions.findIndex((option) => option.value === currentLocale.value)),
)

const languageLabel = computed(() => languageLabels[currentLocale.value])
const closeLabel = computed(() => closeLabels[currentLocale.value])
const triggerLabel = computed(() => `${languageLabel.value}: ${currentLanguage.value.label}`)

const isOpen = ref(false)
const activeIndex = ref(0)
const triggerRef = ref<HTMLButtonElement | null>(null)
const closeButtonRef = ref<HTMLButtonElement | null>(null)
const optionRefs = ref<Array<HTMLButtonElement | null>>([])
const panelStyle = ref<Record<string, string>>({})
let previousBodyOverflow: string | null = null

function setOptionRef(element: unknown, index: number) {
  optionRefs.value[index] = element as HTMLButtonElement | null
}

function updatePanelPosition() {
  if (!isOpen.value || typeof window === 'undefined') return

  if (!window.matchMedia('(min-width: 640px)').matches) {
    panelStyle.value = {}
    return
  }

  const trigger = triggerRef.value
  if (!trigger) return

  const rect = trigger.getBoundingClientRect()
  const panelWidth = 288
  const panelHeight = 280
  const gutter = 12

  const maxRight = Math.max(gutter, window.innerWidth - panelWidth - gutter)
  const right = Math.min(
    maxRight,
    Math.max(gutter, window.innerWidth - rect.right),
  )

  let top = rect.bottom + 8
  if (top + panelHeight > window.innerHeight - gutter) {
    const positionAbove = rect.top - panelHeight - 8
    top =
      positionAbove >= gutter
        ? positionAbove
        : Math.max(gutter, window.innerHeight - panelHeight - gutter)
  }

  panelStyle.value = {
    top: `${top}px`,
    right: `${right}px`,
  }
}

function focusOption(index: number) {
  const nextIndex = (index + languageOptions.length) % languageOptions.length
  activeIndex.value = nextIndex
  nextTick(() => optionRefs.value[nextIndex]?.focus({ preventScroll: true }))
}

function openMenu(index = currentIndex.value) {
  if (isOpen.value) return

  activeIndex.value = index
  if (typeof document !== 'undefined') {
    previousBodyOverflow = document.body.style.overflow
    document.body.style.overflow = 'hidden'
  }
  isOpen.value = true

  nextTick(() => {
    updatePanelPosition()
    window.addEventListener('resize', updatePanelPosition)
    window.addEventListener('scroll', updatePanelPosition, true)
    optionRefs.value[activeIndex.value]?.focus({ preventScroll: true })
  })
}

function closeMenu(restoreFocus = true) {
  if (!isOpen.value) return

  isOpen.value = false
  panelStyle.value = {}
  if (typeof document !== 'undefined' && previousBodyOverflow !== null) {
    document.body.style.overflow = previousBodyOverflow
    previousBodyOverflow = null
  }
  window.removeEventListener('resize', updatePanelPosition)
  window.removeEventListener('scroll', updatePanelPosition, true)

  if (restoreFocus) {
    nextTick(() => triggerRef.value?.focus({ preventScroll: true }))
  }
}

function toggleMenu() {
  if (isOpen.value) {
    closeMenu()
  } else {
    openMenu()
  }
}

function selectLanguage(option: LocaleOption, index: number) {
  activeIndex.value = index
  setLocale(option.value)
  closeMenu()
}

function handleTriggerKeydown(event: KeyboardEvent) {
  if (event.key === 'ArrowDown') {
    event.preventDefault()
    openMenu(currentIndex.value)
  } else if (event.key === 'ArrowUp') {
    event.preventDefault()
    openMenu(languageOptions.length - 1)
  }
}

function handlePanelKeydown(event: KeyboardEvent) {
  if (event.key === 'Escape') {
    event.preventDefault()
    closeMenu()
    return
  }

  const target = event.target
  if (!(target instanceof HTMLElement) || !target.closest('[role="menu"]')) {
    if (event.key === 'Tab') {
      trapDialogTab(event)
    }
    return
  }

  if (event.key === 'ArrowDown') {
    event.preventDefault()
    focusOption(activeIndex.value + 1)
  } else if (event.key === 'ArrowUp') {
    event.preventDefault()
    focusOption(activeIndex.value - 1)
  } else if (event.key === 'Home') {
    event.preventDefault()
    focusOption(0)
  } else if (event.key === 'End') {
    event.preventDefault()
    focusOption(languageOptions.length - 1)
  } else if (event.key === 'Tab') {
    trapDialogTab(event)
  }
}

function trapDialogTab(event: KeyboardEvent) {
  const focusable = [
    closeButtonRef.value,
    ...optionRefs.value,
  ].filter(
    (element): element is HTMLButtonElement => element !== null && element.tabIndex >= 0,
  )

  const first = focusable[0]
  const last = focusable[focusable.length - 1]
  if (!first || !last) return

  if (event.shiftKey && document.activeElement === first) {
    event.preventDefault()
    last.focus()
  } else if (!event.shiftKey && document.activeElement === last) {
    event.preventDefault()
    first.focus()
  }
}

onBeforeUnmount(() => {
  if (typeof window === 'undefined') return
  window.removeEventListener('resize', updatePanelPosition)
  window.removeEventListener('scroll', updatePanelPosition, true)
  if (previousBodyOverflow !== null) {
    document.body.style.overflow = previousBodyOverflow
    previousBodyOverflow = null
  }
})
</script>

<template>
  <button
    ref="triggerRef"
    type="button"
    dir="ltr"
    aria-haspopup="dialog"
    aria-controls="locale-switcher-dialog"
    :aria-expanded="isOpen"
    :aria-label="triggerLabel"
    class="inline-flex min-h-10 items-center gap-2 rounded-full border border-brand/35 bg-app-surface px-3.5 text-xs font-semibold text-tx-primary shadow-sm transition hover:border-brand/70 hover:bg-app-surface/90 focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-brand"
    @click="toggleMenu"
    @keydown="handleTriggerKeydown"
  >
    <svg
      viewBox="0 0 24 24"
      class="size-4 shrink-0 text-brand"
      fill="none"
      stroke="currentColor"
      stroke-width="1.7"
      stroke-linecap="round"
      stroke-linejoin="round"
      aria-hidden="true"
    >
      <circle cx="12" cy="12" r="9" />
      <path d="M3 12h18M12 3a15 15 0 0 1 0 18M12 3a15 15 0 0 0 0 18" />
    </svg>
    <span>{{ currentLanguage.label }}</span>
    <svg
      viewBox="0 0 24 24"
      class="size-3.5 shrink-0 text-tx-muted transition-transform duration-200"
      :class="{ 'rotate-180': isOpen }"
      fill="none"
      stroke="currentColor"
      stroke-width="2"
      stroke-linecap="round"
      stroke-linejoin="round"
      aria-hidden="true"
    >
      <path d="m6 9 6 6 6-6" />
    </svg>
  </button>

  <Teleport to="body">
    <Transition
      enter-active-class="transition-opacity duration-150"
      enter-from-class="opacity-0"
      enter-to-class="opacity-100"
      leave-active-class="transition-opacity duration-150"
      leave-from-class="opacity-100"
      leave-to-class="opacity-0"
    >
      <div
        v-if="isOpen"
        class="fixed inset-0 z-[100] bg-black/55 backdrop-blur-[2px] sm:bg-black/10 sm:backdrop-blur-0"
        @click.self="closeMenu"
        @keydown="handlePanelKeydown"
      >
        <Transition
          appear
          enter-active-class="transition duration-200 ease-out"
          enter-from-class="translate-y-full sm:translate-y-2 sm:scale-95"
          enter-to-class="translate-y-0 sm:scale-100"
          leave-active-class="transition duration-150 ease-in"
          leave-from-class="translate-y-0 sm:scale-100"
          leave-to-class="translate-y-full sm:translate-y-2 sm:scale-95"
        >
          <section
            id="locale-switcher-dialog"
            role="dialog"
            aria-modal="true"
            aria-labelledby="locale-switcher-title"
            :style="panelStyle"
            class="fixed inset-x-0 bottom-0 z-[101] w-full rounded-t-[1.75rem] border border-border-subtle bg-app-surface pb-[max(16px,env(safe-area-inset-bottom))] shadow-2xl sm:inset-x-auto sm:bottom-auto sm:w-72 sm:rounded-2xl sm:pb-3"
          >
            <div class="mx-auto mb-3 mt-3 h-1.5 w-10 rounded-full bg-tx-muted/50 sm:hidden" />

            <header class="flex items-center justify-between px-5 pb-3 pt-1 sm:px-4 sm:pt-3">
              <h2 id="locale-switcher-title" class="text-base font-bold text-tx-primary">
                {{ languageLabel }}
              </h2>
              <button
                ref="closeButtonRef"
                type="button"
                :aria-label="closeLabel"
                class="grid size-9 place-items-center rounded-full text-tx-secondary transition hover:bg-app-bg hover:text-tx-primary focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-brand"
                @click="closeMenu"
              >
                <svg
                  viewBox="0 0 24 24"
                  class="size-4"
                  fill="none"
                  stroke="currentColor"
                  stroke-width="2"
                  stroke-linecap="round"
                  aria-hidden="true"
                >
                  <path d="m6 6 12 12M18 6 6 18" />
                </svg>
              </button>
            </header>

            <div role="menu" :aria-label="languageLabel" class="space-y-1 px-3 sm:px-2">
              <button
                v-for="(option, index) in languageOptions"
                :key="option.value"
                :ref="(element) => setOptionRef(element, index)"
                type="button"
                role="menuitemradio"
                :aria-checked="currentLocale === option.value"
                :tabindex="activeIndex === index ? 0 : -1"
                :lang="option.value"
                :dir="option.direction"
                class="flex min-h-[60px] w-full items-center justify-between rounded-2xl border px-4 text-start text-base font-semibold transition focus-visible:outline-2 focus-visible:outline-offset-[-2px] focus-visible:outline-brand"
                :class="
                  currentLocale === option.value
                    ? 'border-brand/35 bg-brand/10 text-tx-primary'
                    : 'border-transparent text-tx-secondary hover:border-border-subtle hover:bg-app-bg hover:text-tx-primary'
                "
                @click="selectLanguage(option, index)"
                @focus="activeIndex = index"
              >
                <span>{{ option.label }}</span>
                <span
                  v-if="currentLocale === option.value"
                  class="grid size-7 shrink-0 place-items-center rounded-full bg-brand text-app-bg"
                  aria-hidden="true"
                >
                  <svg
                    viewBox="0 0 24 24"
                    class="size-4"
                    fill="none"
                    stroke="currentColor"
                    stroke-width="2.5"
                    stroke-linecap="round"
                    stroke-linejoin="round"
                  >
                    <path d="m5 12 4 4L19 6" />
                  </svg>
                </span>
                <span
                  v-else
                  class="size-7 shrink-0 rounded-full border border-border-subtle"
                  aria-hidden="true"
                />
              </button>
            </div>
          </section>
        </Transition>
      </div>
    </Transition>
  </Teleport>
</template>
