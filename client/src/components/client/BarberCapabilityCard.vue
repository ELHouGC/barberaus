<script setup lang="ts">
import { ref } from 'vue'
import { useI18n } from 'vue-i18n'
import { useRouter } from 'vue-router'

import { useApiError } from '@/composables/useApiError'
import { useAuthStore } from '@/stores/auth'

const props = defineProps<{
  hasBarberProfile: boolean
}>()

const { t, locale } = useI18n()
const router = useRouter()
const authStore = useAuthStore()
const apiError = useApiError()
const isBusy = ref(false)
const errorMessage = ref('')

async function handleAction() {
  if (isBusy.value) return

  errorMessage.value = ''

  if (!props.hasBarberProfile) {
    await router.push({ name: 'barber-onboarding' })
    return
  }

  isBusy.value = true
  try {
    const result = await authStore.switchWorkspace('BARBER')
    if (!result.success) {
      errorMessage.value = apiError.translate(result.error.i18n_key)
      return
    }
    await router.push({ name: 'barber-workspace' })
  } finally {
    isBusy.value = false
  }
}
</script>

<template>
  <section class="rounded-2xl border border-border-subtle bg-app-surface p-4">
    <div class="flex items-start gap-3">
      <span class="grid size-10 shrink-0 place-items-center rounded-xl bg-brand/10 text-brand">
        <svg viewBox="0 0 24 24" class="size-5" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
          <circle cx="6" cy="6" r="3" />
          <circle cx="6" cy="18" r="3" />
          <path d="m8 8 12 12M8 16 20 4" />
        </svg>
      </span>

      <div class="min-w-0 flex-1">
        <p class="text-[10px] font-bold uppercase tracking-[0.16em] text-brand">
          {{ t('client.barber.eyebrow') }}
        </p>
        <h2 class="mt-1 font-bold text-tx-primary">
          {{ hasBarberProfile ? t('client.barber.existingTitle') : t('client.barber.newTitle') }}
        </h2>
        <p class="mt-1 text-sm leading-6 text-tx-secondary">
          {{ hasBarberProfile ? t('client.barber.existingDescription') : t('client.barber.newDescription') }}
        </p>
      </div>
    </div>

    <button
      type="button"
      class="mt-4 flex min-h-11 w-full items-center justify-between rounded-xl border border-brand/40 px-4 text-sm font-bold text-brand transition hover:bg-brand/10 focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-brand disabled:cursor-wait disabled:opacity-60"
      :disabled="isBusy"
      @click="handleAction"
    >
      {{ isBusy ? t('client.barber.switching') : (hasBarberProfile ? t('client.barber.switchAction') : t('client.barber.becomeAction')) }}
      <svg viewBox="0 0 24 24" :class="['size-4', { 'rotate-180': locale === 'ar' }]" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
        <path d="m9 18 6-6-6-6" />
      </svg>
    </button>

    <p v-if="errorMessage" class="mt-3 text-xs leading-5 text-status-danger" role="alert">
      {{ errorMessage }}
    </p>
  </section>
</template>
