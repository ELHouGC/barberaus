<script setup lang="ts">
import { computed, onMounted, ref } from 'vue'
import { useI18n } from 'vue-i18n'
import { useRouter } from 'vue-router'
import LocaleSwitcher from '@/components/LocaleSwitcher.vue'

import { useApiError } from '@/composables/useApiError'
import { useAuthStore } from '@/stores/auth'
import { barberProfileApi } from '@/transport/barber-profile.api'
import type { BarberSpecialty } from '@/transport/barber-profile.contracts'

const { t, locale } = useI18n()
const router = useRouter()
const authStore = useAuthStore()
const apiError = useApiError()

const currentStep = ref(0)
const displayName = ref('')
const selectedSpecialtyKeys = ref<string[]>([])
const specialties = ref<BarberSpecialty[]>([])
const isLoadingCatalog = ref(false)
const isSubmitting = ref(false)
const isSwitching = ref(false)
const profileCreated = ref(false)
const errorMessage = ref('')

const stepNumber = computed(() => currentStep.value + 1)
const progressPercent = computed(() => ((currentStep.value + 1) / 4) * 100)
const selectedSpecialties = computed(() =>
  specialties.value.filter((specialty) =>
    selectedSpecialtyKeys.value.includes(specialty.specialty_key),
  ),
)

function specialtyName(specialty: BarberSpecialty): string {
  return specialty.display_name[locale.value] ?? specialty.display_name.en ?? specialty.specialty_key
}

async function loadSpecialties() {
  isLoadingCatalog.value = true
  errorMessage.value = ''
  try {
    const response = await barberProfileApi.listSpecialties()
    if (!response.success) {
      errorMessage.value = apiError.translate(response.error.i18n_key)
      return
    }
    specialties.value = response.data
  } finally {
    isLoadingCatalog.value = false
  }
}

function goBack() {
  errorMessage.value = ''
  if (currentStep.value > 0) {
    currentStep.value -= 1
    return
  }
  router.push({ name: 'client-profile' })
}

function goNext() {
  errorMessage.value = ''
  if (currentStep.value === 1 && !displayName.value.trim()) {
    errorMessage.value = t('validation.required')
    return
  }
  if (currentStep.value === 2 && selectedSpecialtyKeys.value.length === 0) {
    errorMessage.value = t('validation.required')
    return
  }
  if (currentStep.value < 3) currentStep.value += 1
}

async function switchToBarberWorkspace() {
  isSwitching.value = true
  errorMessage.value = ''
  try {
    // Refresh first so the client store learns the newly created capability.
    // The switch endpoint still performs its own authoritative ownership check.
    await authStore.refreshSession()
    const result = await authStore.switchWorkspace('BARBER')
    if (!result.success) {
      errorMessage.value = t('client.barberOnboarding.switchFailed')
      return
    }
    await router.replace({ name: 'barber-workspace' })
  } finally {
    isSwitching.value = false
  }
}

async function createProfile() {
  if (isSubmitting.value || !displayName.value.trim() || selectedSpecialtyKeys.value.length === 0) {
    return
  }

  isSubmitting.value = true
  errorMessage.value = ''
  try {
    const response = await barberProfileApi.createMine({
      display_name: displayName.value.trim(),
      specialties: selectedSpecialtyKeys.value,
    })
    if (!response.success) {
      errorMessage.value = apiError.translate(response.error.i18n_key)
      return
    }

    profileCreated.value = true
    await switchToBarberWorkspace()
  } finally {
    isSubmitting.value = false
  }
}

onMounted(loadSpecialties)
</script>

<template>
  <main class="min-h-[100dvh] bg-app-bg px-5 pb-10 pt-8 text-tx-primary">
    <div class="mx-auto w-full max-w-[480px] space-y-6">
      <header class="flex items-center justify-between gap-4">
        <button
          type="button"
          class="min-h-11 rounded-xl px-3 text-sm font-semibold text-tx-secondary hover:bg-app-surface"
          @click="goBack"
        >
          {{ t('client.barberOnboarding.back') }}
        </button>
        <div class="flex items-center gap-3">
          <LocaleSwitcher />
          <p class="text-[10px] font-bold uppercase tracking-[0.18em] text-brand">
            {{ t('client.barberOnboarding.eyebrow') }}
          </p>
        </div>
      </header>

      <section v-if="profileCreated" class="space-y-5">
        <div class="grid size-14 place-items-center rounded-2xl bg-brand/10 text-brand">
          <svg viewBox="0 0 24 24" class="size-7" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
            <path d="m5 12 4 4L19 6" />
          </svg>
        </div>
        <div>
          <h1 class="text-2xl font-extrabold tracking-tight">{{ t('client.barberOnboarding.createdTitle') }}</h1>
          <p class="mt-2 text-sm leading-6 text-tx-secondary">{{ displayName }}</p>
        </div>
        <div class="rounded-2xl border border-border-subtle bg-app-surface p-4">
          <p class="text-xs font-bold uppercase tracking-wide text-tx-muted">
            {{ t('client.barberOnboarding.selectedSpecialties') }}
          </p>
          <div class="mt-3 flex flex-wrap gap-2">
            <span
              v-for="specialty in selectedSpecialties"
              :key="specialty.specialty_key"
              class="rounded-full border border-border-subtle px-3 py-1.5 text-sm"
            >
              {{ specialtyName(specialty) }}
            </span>
          </div>
        </div>
        <p v-if="errorMessage" class="text-sm leading-6 text-status-danger" role="alert">
          {{ errorMessage }}
        </p>
        <button
          type="button"
          class="min-h-12 w-full rounded-xl bg-brand px-5 font-bold text-app-bg disabled:opacity-60"
          :disabled="isSwitching"
          @click="switchToBarberWorkspace"
        >
          {{ isSwitching ? t('client.barber.switching') : t('client.barberOnboarding.switchAction') }}
        </button>
        <button
          type="button"
          class="min-h-11 w-full rounded-xl border border-border-subtle px-5 text-sm font-semibold"
          @click="router.replace({ name: 'clientfeed' })"
        >
          {{ t('client.barberOnboarding.clientReturnAction') }}
        </button>
      </section>

      <template v-else>
        <div class="space-y-3">
          <div class="flex items-center justify-between text-xs font-semibold text-tx-muted">
            <span>{{ t('client.barberOnboarding.continue') }}</span>
            <span>{{ stepNumber }} / 4</span>
          </div>
          <div class="h-1.5 overflow-hidden rounded-full bg-app-surface">
            <div
              class="h-full rounded-full bg-brand transition-all"
              :style="{ width: progressPercent + '%' }"
            />
          </div>
        </div>

        <section v-if="currentStep === 0" class="space-y-5">
          <div class="grid size-14 place-items-center rounded-2xl bg-brand/10 text-brand">
            <svg viewBox="0 0 24 24" class="size-7" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
              <circle cx="6" cy="6" r="3" />
              <circle cx="6" cy="18" r="3" />
              <path d="m8 8 12 12M8 16 20 4" />
            </svg>
          </div>
          <div>
            <h1 class="text-3xl font-extrabold tracking-tight">{{ t('client.barberOnboarding.title') }}</h1>
            <p class="mt-3 text-sm leading-6 text-tx-secondary">
              {{ t('client.barberOnboarding.intro') }}
            </p>
          </div>
        </section>

        <section v-else-if="currentStep === 1" class="space-y-5">
          <div>
            <h1 class="text-2xl font-extrabold tracking-tight">{{ t('client.barberOnboarding.publicIdentityTitle') }}</h1>
            <p class="mt-2 text-sm leading-6 text-tx-secondary">
              {{ t('client.barberOnboarding.publicIdentityDescription') }}
            </p>
          </div>
          <label class="block space-y-2">
            <span class="text-sm font-semibold">{{ t('client.barberOnboarding.displayNameLabel') }}</span>
            <input
              v-model="displayName"
              type="text"
              dir="auto"
              autocomplete="nickname"
              class="min-h-12 w-full rounded-xl border border-border-subtle bg-app-surface px-4 text-base outline-none focus:border-brand"
              :placeholder="t('client.barberOnboarding.displayNameLabel')"
            />
          </label>
        </section>

        <section v-else-if="currentStep === 2" class="space-y-5">
          <div>
            <h1 class="text-2xl font-extrabold tracking-tight">{{ t('client.barberOnboarding.specialtiesTitle') }}</h1>
            <p class="mt-2 text-sm leading-6 text-tx-secondary">
              {{ t('client.barberOnboarding.specialtiesDescription') }}
            </p>
          </div>

          <div v-if="isLoadingCatalog" class="rounded-xl border border-border-subtle bg-app-surface p-4 text-sm text-tx-secondary">
            {{ t('client.barberOnboarding.loadingCatalog') }}
          </div>
          <div v-else-if="specialties.length" class="space-y-2">
            <label
              v-for="specialty in specialties"
              :key="specialty.specialty_key"
              class="flex min-h-14 cursor-pointer items-center gap-3 rounded-xl border border-border-subtle bg-app-surface px-4"
            >
              <input
                v-model="selectedSpecialtyKeys"
                type="checkbox"
                :value="specialty.specialty_key"
                class="size-4 accent-current"
              />
              <span class="text-sm font-semibold">{{ specialtyName(specialty) }}</span>
            </label>
          </div>
          <div v-else class="rounded-xl border border-border-subtle bg-app-surface p-4">
            <p class="text-sm text-tx-secondary">{{ t('client.barberOnboarding.catalogUnavailable') }}</p>
            <button type="button" class="mt-3 text-sm font-bold text-brand" @click="loadSpecialties">
              {{ t('client.barberOnboarding.retry') }}
            </button>
          </div>
          <p class="text-xs text-tx-muted">
            {{ t('client.barberOnboarding.selectedSpecialties') }}: {{ selectedSpecialtyKeys.length }}
          </p>
        </section>

        <section v-else class="space-y-5">
          <div>
            <h1 class="text-2xl font-extrabold tracking-tight">{{ t('client.barberOnboarding.reviewTitle') }}</h1>
            <p class="mt-2 text-sm leading-6 text-tx-secondary">
              {{ t('client.barberOnboarding.reviewDescription') }}
            </p>
          </div>
          <div class="space-y-4 rounded-2xl border border-border-subtle bg-app-surface p-4">
            <div>
              <p class="text-xs font-bold uppercase tracking-wide text-tx-muted">
                {{ t('client.barberOnboarding.displayNameLabel') }}
              </p>
              <p class="mt-1 font-bold">{{ displayName.trim() }}</p>
            </div>
            <div>
              <p class="text-xs font-bold uppercase tracking-wide text-tx-muted">
                {{ t('client.barberOnboarding.selectedSpecialties') }}
              </p>
              <div class="mt-2 flex flex-wrap gap-2">
                <span
                  v-for="specialty in selectedSpecialties"
                  :key="specialty.specialty_key"
                  class="rounded-full border border-border-subtle px-3 py-1.5 text-sm"
                >
                  {{ specialtyName(specialty) }}
                </span>
              </div>
            </div>
          </div>
        </section>

        <p v-if="errorMessage" class="text-sm leading-6 text-status-danger" role="alert">
          {{ errorMessage }}
        </p>

        <div class="flex gap-3 pt-3">
          <button
            v-if="currentStep > 0"
            type="button"
            class="min-h-12 flex-1 rounded-xl border border-border-subtle px-4 text-sm font-semibold"
            @click="goBack"
          >
            {{ t('client.barberOnboarding.back') }}
          </button>
          <button
            v-if="currentStep < 3"
            type="button"
            class="min-h-12 flex-1 rounded-xl bg-brand px-5 font-bold text-app-bg disabled:opacity-50"
            :disabled="
              (currentStep === 1 && !displayName.trim()) ||
              (currentStep === 2 && (isLoadingCatalog || selectedSpecialtyKeys.length === 0 || specialties.length === 0))
            "
            @click="goNext"
          >
            {{ t('client.barberOnboarding.continue') }}
          </button>
          <button
            v-else
            type="button"
            class="min-h-12 flex-1 rounded-xl bg-brand px-5 font-bold text-app-bg disabled:cursor-wait disabled:opacity-50"
            :disabled="isSubmitting || !displayName.trim() || selectedSpecialtyKeys.length === 0"
            @click="createProfile"
          >
            {{ isSubmitting ? t('client.barber.switching') : t('client.barberOnboarding.createAction') }}
          </button>
        </div>
      </template>
    </div>
  </main>
</template>
