<script setup lang="ts">
import { computed } from 'vue'
import { RouterLink } from 'vue-router'
import { useI18n } from 'vue-i18n'

import BarberCapabilityCard from '@/components/client/BarberCapabilityCard.vue'
import { useAuthStore } from '@/stores/auth'
import { useClientProfileStore } from '@/stores/client-profile.store'

const { t, locale } = useI18n()
const authStore = useAuthStore()
const clientProfileStore = useClientProfileStore()

const followedBarberCount = computed(
  () => clientProfileStore.profile?.followed_barber_ids.length ?? 0,
)
</script>

<template>
  <div class="space-y-8 px-5 pb-8 pt-8">
    <header class="space-y-3">
      <p class="text-[10px] font-bold uppercase tracking-[0.18em] text-brand">
        {{ t('client.home.eyebrow') }}
      </p>
      <h1 class="max-w-sm text-[2.15rem] leading-[1.08] font-extrabold tracking-[-0.045em] text-tx-primary">
        {{ t('client.home.title') }}
      </h1>
      <p class="max-w-md text-sm leading-6 text-tx-secondary">
        {{ t('client.home.intro') }}
      </p>
    </header>

    <RouterLink
      :to="{ name: 'client-discovery' }"
      class="group relative isolate block overflow-hidden rounded-[1.75rem] border border-brand/25 bg-[linear-gradient(135deg,#2A1D0D_0%,#21190F_42%,#18181B_100%)] p-5 transition hover:border-brand/50 focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-brand"
    >
      <div class="pointer-events-none absolute -end-12 -top-16 size-56 rounded-full border border-brand/15" />
      <div class="pointer-events-none absolute -end-1 -top-5 size-36 rounded-full border border-brand/15" />
      <div class="relative">
        <span class="inline-flex items-center gap-2 rounded-full border border-brand/30 bg-app-bg/35 px-3 py-1.5 text-[10px] font-bold uppercase tracking-[0.14em] text-[#FCD285]">
          <svg viewBox="0 0 24 24" class="size-3.5" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
            <circle cx="10.8" cy="10.8" r="6.8" />
            <path d="m16 16 5 5" />
          </svg>
          {{ t('client.home.discoveryEyebrow') }}
        </span>
        <h2 class="mt-5 max-w-[17rem] text-[1.65rem] leading-tight font-extrabold tracking-[-0.035em] text-white">
          {{ t('client.home.discoveryTitle') }}
        </h2>
        <p class="mt-2 max-w-[18rem] text-sm leading-6 text-[#D4D4D8]">
          {{ t('client.home.discoveryDescription') }}
        </p>
        <span class="mt-5 inline-flex min-h-11 items-center gap-2 rounded-xl bg-brand px-4 text-sm font-extrabold text-app-bg transition group-hover:bg-brand-hover">
          {{ t('client.home.discoverAction') }}
          <svg viewBox="0 0 24 24" :class="['size-4', { 'rotate-180': locale === 'ar' }]" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
            <path d="M5 12h14M13 6l6 6-6 6" />
          </svg>
        </span>
      </div>
    </RouterLink>

    <section class="space-y-3">
      <div class="flex items-center justify-between gap-3">
        <h2 class="text-lg font-extrabold tracking-tight text-tx-primary">
          {{ t('client.home.feedTitle') }}
        </h2>
        <span class="rounded-full border border-border-subtle px-2.5 py-1 text-[10px] font-semibold uppercase tracking-wide text-tx-muted">
          {{ t('client.home.feedLabel') }}
        </span>
      </div>

      <div class="rounded-2xl border border-dashed border-border-subtle bg-app-surface px-5 py-8 text-center">
        <span class="mx-auto grid size-12 place-items-center rounded-2xl bg-brand/10 text-brand">
          <svg viewBox="0 0 24 24" class="size-6" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
            <rect x="3" y="3" width="18" height="18" rx="3" />
            <circle cx="8.5" cy="8.5" r="1.5" />
            <path d="m21 15-5-5L5 21" />
          </svg>
        </span>
        <h3 class="mt-4 text-base font-bold text-tx-primary">
          {{ t('client.home.feedEmptyTitle') }}
        </h3>
        <p class="mx-auto mt-2 max-w-sm text-sm leading-6 text-tx-secondary">
          {{
            followedBarberCount > 0
              ? t('client.home.feedEmptyFollowing', { count: followedBarberCount })
              : t('client.home.feedEmptyNoFollowing')
          }}
        </p>
        <RouterLink
          :to="{ name: 'client-discovery' }"
          class="mt-5 inline-flex min-h-10 items-center justify-center rounded-xl border border-border-subtle px-4 text-sm font-bold text-tx-primary transition hover:border-brand hover:text-brand focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-brand"
        >
          {{ t('client.home.feedDiscoverAction') }}
        </RouterLink>
      </div>
    </section>

    <BarberCapabilityCard :has-barber-profile="authStore.hasBarberProfile" />
  </div>
</template>
