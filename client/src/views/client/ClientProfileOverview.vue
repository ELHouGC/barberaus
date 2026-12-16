<script setup lang="ts">
import { computed } from 'vue'
import { storeToRefs } from 'pinia'
import { RouterLink } from 'vue-router'
import { useI18n } from 'vue-i18n'

import BarberCapabilityCard from '@/components/client/BarberCapabilityCard.vue'
import { useAuthStore } from '@/stores/auth'
import { useClientProfileStore } from '@/stores/client-profile.store'
import { cloudinaryAvatarDisplayUrl } from '@/utils/cloudinaryAvatarUrl'

const { t } = useI18n()
const authStore = useAuthStore()
const profileStore = useClientProfileStore()
const { profile } = storeToRefs(profileStore)

const avatarUrl = computed(() => {
  const avatar = profile.value?.avatar
  return avatar
    ? cloudinaryAvatarDisplayUrl(avatar.avatar_url, avatar.crop_coordinates)
    : null
})

const selectedStyles = computed(() => profile.value?.selected_styles ?? [])
const followedBarberCount = computed(
  () => profile.value?.followed_barber_ids.length ?? 0,
)

function formatStyleTag(value: string): string {
  return value
    .replace(/([a-z0-9])([A-Z])/g, '$1 $2')
    .replace(/[_-]+/g, ' ')
    .replace(/\b[a-z]/g, (letter) => letter.toUpperCase())
}
</script>

<template>
  <div class="space-y-7 px-5 pb-8 pt-8">
    <header>
      <p class="text-[10px] font-bold uppercase tracking-[0.18em] text-brand">
        {{ t('client.profile.eyebrow') }}
      </p>
      <h1 class="mt-2 text-3xl font-extrabold tracking-tight text-tx-primary">
        {{ t('client.profile.title') }}
      </h1>
    </header>

    <section class="flex items-center gap-4 rounded-2xl border border-border-subtle bg-app-surface p-4">
      <span class="grid size-16 shrink-0 place-items-center overflow-hidden rounded-full border border-brand/30 bg-brand/10 text-brand">
        <img v-if="avatarUrl" :src="avatarUrl" alt="" class="size-full object-cover" />
        <svg v-else viewBox="0 0 24 24" class="size-7" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
          <circle cx="12" cy="8" r="4" />
          <path d="M4 21v-2a5 5 0 0 1 5-5h6a5 5 0 0 1 5 5v2" />
        </svg>
      </span>
      <div class="min-w-0">
        <h2 class="font-bold text-tx-primary">{{ t('client.profile.identityTitle') }}</h2>
        <p class="mt-1 text-sm text-tx-secondary">{{ t('client.profile.accountType') }}</p>
      </div>
    </section>

    <section class="rounded-2xl border border-border-subtle bg-app-surface p-4">
      <div class="flex items-center justify-between gap-3">
        <h2 class="font-extrabold text-tx-primary">{{ t('client.profile.styleTitle') }}</h2>
        <span class="rounded-full bg-brand/10 px-2.5 py-1 text-xs font-bold text-brand">
          {{ selectedStyles.length }}
        </span>
      </div>
      <p class="mt-1 text-sm leading-6 text-tx-secondary">
        {{ t('client.profile.styleDescription') }}
      </p>

      <ul v-if="selectedStyles.length" class="mt-4 flex flex-wrap gap-2">
        <li
          v-for="style in selectedStyles"
          :key="style"
          class="rounded-full border border-border-subtle px-3 py-1.5 text-sm text-tx-primary"
        >
          {{ formatStyleTag(style) }}
        </li>
      </ul>
      <p v-else class="mt-3 text-sm text-tx-muted">
        {{ t('client.profile.noStyles') }}
      </p>
    </section>

    <RouterLink
      :to="{ name: 'client-discovery' }"
      class="flex min-h-14 items-center justify-between rounded-2xl border border-border-subtle bg-app-surface px-4 transition hover:border-brand focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-brand"
    >
      <span>
        <span class="block text-sm font-bold text-tx-primary">{{ t('client.profile.followingTitle') }}</span>
        <span class="mt-1 block text-xs text-tx-secondary">{{ t('client.profile.followingCount', { count: followedBarberCount }) }}</span>
      </span>
      <svg viewBox="0 0 24 24" class="size-5 text-tx-muted" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
        <path d="m9 18 6-6-6-6" />
      </svg>
    </RouterLink>

    <BarberCapabilityCard :is-barber-profile-active="authStore.isBarberActive" />
  </div>
</template>
