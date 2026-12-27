<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref } from 'vue'
import { useRoute, useRouter } from 'vue-router'
import { storeToRefs } from 'pinia'
import { useI18n } from 'vue-i18n'
import LocaleSwitcher from '@/components/LocaleSwitcher.vue'
import { useClientProfileStore } from '@/stores/client-profile.store'

const route = useRoute()
const router = useRouter()
const profileStore = useClientProfileStore()
const { status } = storeToRefs(profileStore)
const { t } = useI18n()

// Only known internal destinations are accepted; never redirect to an arbitrary URL.
const nextPath = computed(() =>
  route.query.next === '/onboarding' ? '/onboarding' : '/clientfeed'
)
const isChecking = ref(false)
let pollTimer: ReturnType<typeof setInterval> | undefined

async function checkAgain() {
  if (isChecking.value) return

  isChecking.value = true
  await profileStore.restoreForCurrentSession(true)
  isChecking.value = false

  if (status.value === 'ready') {
    await router.replace(nextPath.value)
  }
}

onMounted(() => {
  if (status.value === 'ready') {
    void router.replace(nextPath.value)
    return
  }

  // Profile reads are cheap and the outbox worker is independent of this
  // client. Poll until the backend projection is ready, while keeping a
  // manual retry available for intermittent network failures.
  void checkAgain()
  pollTimer = setInterval(() => {
    if (status.value === 'ready') {
      if (pollTimer) clearInterval(pollTimer)
      pollTimer = undefined
      return
    }
    void checkAgain()
  }, 5000)
})

onBeforeUnmount(() => {
  if (pollTimer) clearInterval(pollTimer)
})
</script>

<template>
  <main class="mx-auto flex min-h-[80vh] w-full max-w-md flex-col justify-center px-6">
    <div class="mb-4 flex justify-end">
      <LocaleSwitcher />
    </div>
    <div class="rounded-2xl border border-border-subtle bg-app-surface p-6 text-center shadow-sm">
      <div class="mx-auto mb-5 flex size-12 items-center justify-center rounded-full bg-brand/10 text-brand">
        <svg
          v-if="isChecking || status === 'loading'"
          class="size-6 animate-spin"
          viewBox="0 0 24 24"
          fill="none"
          aria-hidden="true"
        >
          <circle cx="12" cy="12" r="9" stroke="currentColor" stroke-opacity=".25" stroke-width="3" />
          <path d="M21 12a9 9 0 0 0-9-9" stroke="currentColor" stroke-width="3" stroke-linecap="round" />
        </svg>
        <svg v-else class="size-6" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" aria-hidden="true">
          <path d="M12 3v3m0 12v3M3 12h3m12 0h3M5.64 5.64l2.12 2.12m8.48 8.48 2.12 2.12m0-12.72-2.12 2.12m-8.48 8.48-2.12 2.12" stroke-linecap="round" />
        </svg>
      </div>

      <h1 class="text-xl font-semibold text-tx-primary">
        {{ t('auth.profileRecovery.title') }}
      </h1>

      <p class="mt-3 text-sm leading-6 text-tx-secondary">
        {{
          status === 'error'
            ? t('auth.profileRecovery.error')
            : t('auth.profileRecovery.pending')
        }}
      </p>

      <button
        type="button"
        :disabled="isChecking || status === 'loading'"
        @click="checkAgain"
        class="mt-6 inline-flex h-11 w-full items-center justify-center rounded-lg bg-brand px-4 text-sm font-semibold text-black transition hover:brightness-95 disabled:cursor-not-allowed disabled:opacity-60"
      >
        {{ isChecking || status === 'loading'
          ? t('auth.profileRecovery.checking')
          : t('auth.profileRecovery.retry') }}
      </button>

      <p class="mt-4 text-xs text-tx-muted">
        {{ t('auth.profileRecovery.safeToClose') }}
      </p>
    </div>
  </main>
</template>
