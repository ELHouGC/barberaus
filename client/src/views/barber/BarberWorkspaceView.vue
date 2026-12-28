<script setup lang="ts">
import { onMounted, ref } from 'vue'
import { useI18n } from 'vue-i18n'
import { useRouter } from 'vue-router'

import { useApiError } from '@/composables/useApiError'
import { useAuthStore } from '@/stores/auth'
import { useClientProfileStore } from '@/stores/client-profile.store'
import { barberProfileApi } from '@/transport/barber-profile.api'
import LocaleSwitcher from '@/components/LocaleSwitcher.vue'
import type { BarberProfile } from '@/transport/barber-profile.contracts'

const { t, locale } = useI18n()
const router = useRouter()
const authStore = useAuthStore()
const clientProfileStore = useClientProfileStore()
const apiError = useApiError()

const profile = ref<BarberProfile | null>(null)
const specialtyNames = ref<Record<string, Record<string, string>>>({})
const isLoading = ref(true)
const isSwitching = ref(false)
const errorMessage = ref('')

async function loadProfile() {
  isLoading.value = true
  errorMessage.value = ''
  try {
    const response = await barberProfileApi.getMine()
    if (!response.success) {
      errorMessage.value = apiError.translate(response.error.i18n_key)
      return
    }
    if (!response.data) {
      errorMessage.value = t('client.barberWorkspace.noProfile')
      return
    }
    profile.value = response.data

    // The catalogue stores localized labels separately from the stable keys
    // persisted on the profile.
    try {
      const catalog = await barberProfileApi.listSpecialties()
      if (catalog.success) {
        specialtyNames.value = Object.fromEntries(
          catalog.data.map((specialty) => [specialty.specialty_key, specialty.display_name]),
        )
      }
    } catch (error) {
      console.warn('[barber-workspace] Specialty labels could not be loaded:', error)
    }
  } finally {
    isLoading.value = false
  }
}

async function switchToClient() {
  isSwitching.value = true
  errorMessage.value = ''
  try {
    const result = await authStore.switchWorkspace('CLIENT')
    if (!result.success) {
      errorMessage.value = apiError.translate(result.error.i18n_key)
      return
    }

    // The client projection may have been loaded before the last avatar or
    // profile update. Refresh it after the server confirms the workspace switch.
    await clientProfileStore.restoreForCurrentSession(true)
    await router.replace({ name: 'clientfeed' })
  } finally {
    isSwitching.value = false
  }
}

function displaySpecialty(key: string): string {
  const localized = specialtyNames.value[key]
  const translationKey = `client.barber.specialtyNames.${key}`
  const fallback = t(translationKey)
  return localized?.[locale.value] ?? localized?.en ??
    (fallback === translationKey
      ? key.replace(/[_-]+/g, ' ').replace(/\b[a-z]/g, (letter) => letter.toUpperCase())
      : fallback)
}

onMounted(loadProfile)
</script>

<template>
  <main class="min-h-[100dvh] bg-app-bg px-5 pb-10 pt-8 text-tx-primary">
    <div class="mx-auto w-full max-w-[480px] space-y-6">
      <header class="flex items-start justify-between gap-3">
        <div>
          <p class="text-[10px] font-bold uppercase tracking-[0.18em] text-brand">
            {{ t('client.barberWorkspace.eyebrow') }}
          </p>
          <h1 class="mt-2 text-3xl font-extrabold tracking-tight">
            {{ t('client.barberWorkspace.title') }}
          </h1>
        </div>
        <LocaleSwitcher />
      </header>

      <div v-if="isLoading" class="rounded-2xl border border-border-subtle bg-app-surface p-5 text-sm text-tx-secondary">
        {{ t('client.barberWorkspace.loading') }}
      </div>

      <section v-else-if="profile" class="space-y-5">
        <div class="rounded-2xl border border-border-subtle bg-app-surface p-5">
          <div class="flex items-start justify-between gap-3">
            <div>
              <p class="text-xs font-bold uppercase tracking-wide text-tx-muted">
                {{ t('client.barberWorkspace.published') }}
              </p>
              <h2 dir="auto" class="mt-2 text-2xl font-extrabold">{{ profile.display_name }}</h2>
            </div>
            <span class="rounded-full bg-brand/10 px-3 py-1 text-xs font-bold text-brand">
              {{ t('client.barberWorkspace.published') }}
            </span>
          </div>
          <div class="mt-5">
            <p class="text-xs font-bold uppercase tracking-wide text-tx-muted">
              {{ t('client.barberWorkspace.specialties') }}
            </p>
            <div class="mt-2 flex flex-wrap gap-2">
              <span
                v-for="specialty in profile.specialties"
                :key="specialty"
                class="rounded-full border border-border-subtle px-3 py-1.5 text-sm"
              >
                {{ displaySpecialty(specialty) }}
              </span>
            </div>
          </div>
          <p class="mt-5 text-xs text-tx-muted">
            {{ t('client.barber.existingDescription') }}
          </p>
        </div>
      </section>

      <p v-if="errorMessage" class="text-sm leading-6 text-status-danger" role="alert">
        {{ errorMessage }}
      </p>

      <button
        type="button"
        class="min-h-12 w-full rounded-xl border border-border-subtle bg-app-surface px-5 text-sm font-bold disabled:opacity-60"
        :disabled="isSwitching"
        @click="switchToClient"
      >
        {{ isSwitching ? t('client.barber.switching') : t('client.barberWorkspace.clientWorkspace') }}
      </button>
    </div>
  </main>
</template>
