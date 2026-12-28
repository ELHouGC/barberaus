<script setup lang="ts">
import { computed } from 'vue'
import { storeToRefs } from 'pinia'
import { RouterLink, RouterView, useRoute } from 'vue-router'
import { useI18n } from 'vue-i18n'

import { useClientProfileStore } from '@/stores/client-profile.store'
import { cloudinaryAvatarDisplayUrl } from '@/utils/cloudinaryAvatarUrl'
import LocaleSwitcher from '@/components/LocaleSwitcher.vue'

const route = useRoute()
const { t } = useI18n()
const profileStore = useClientProfileStore()
const { profile } = storeToRefs(profileStore)

const avatarUrl = computed(() => {
  const avatar = profile.value?.avatar
  return avatar
    ? cloudinaryAvatarDisplayUrl(avatar.avatar_url, avatar.crop_coordinates)
    : null
})

const tabs = computed(() => [
  { name: 'clientfeed', label: t('client.navigation.home'), icon: 'home' },
  { name: 'client-discovery', label: t('client.navigation.discover'), icon: 'search' },
  { name: 'client-profile', label: t('client.navigation.profile'), icon: 'profile' },
])
</script>

<template>
  <div class="-my-4 min-h-[100dvh] bg-app-bg text-tx-primary">
    <div class="mx-auto flex min-h-[100dvh] w-full max-w-[480px] flex-col border-x border-border-subtle">
      <header class="flex min-h-16 items-center justify-between border-b border-border-subtle px-5 pt-[env(safe-area-inset-top)]">
        <RouterLink
          :to="{ name: 'clientfeed' }"
          class="flex min-h-11 items-center gap-2.5 rounded-xl font-extrabold tracking-tight focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-brand"
          :aria-label="t('client.navigation.home')"
        >
          <span class="grid size-9 place-items-center rounded-xl bg-brand text-app-bg">
            <svg viewBox="0 0 24 24" class="size-5" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
              <circle cx="6" cy="6" r="3" />
              <circle cx="6" cy="18" r="3" />
              <path d="m8 8 12 12M8 16 20 4" />
            </svg>
          </span>
          <span class="text-lg">Barberaus</span>
        </RouterLink>

        <div class="flex items-center gap-2">
          <LocaleSwitcher />
          <RouterLink
            :to="{ name: 'client-profile' }"
            class="grid size-11 place-items-center rounded-full border border-border-subtle bg-app-surface transition hover:border-brand focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-brand"
            :aria-label="t('client.navigation.openProfile')"
          >
            <img
              v-if="avatarUrl"
              :src="avatarUrl"
              alt=""
              class="size-9 rounded-full object-cover"
            />
            <svg
              v-else
              viewBox="0 0 24 24"
              class="size-5 text-tx-secondary"
              fill="none"
              stroke="currentColor"
              stroke-width="1.7"
              stroke-linecap="round"
              stroke-linejoin="round"
              aria-hidden="true"
            >
              <circle cx="12" cy="8" r="4" />
              <path d="M4 21v-2a5 5 0 0 1 5-5h6a5 5 0 0 1 5 5v2" />
            </svg>
          </RouterLink>
        </div>
      </header>

      <div class="min-h-0 flex-1">
        <RouterView />
      </div>

      <nav
        class="sticky bottom-0 z-40 grid grid-cols-3 border-t border-border-subtle bg-app-bg/95 px-3 pt-2 pb-[max(8px,env(safe-area-inset-bottom))] backdrop-blur-xl"
        :aria-label="t('client.navigation.label')"
      >
        <RouterLink
          v-for="tab in tabs"
          :key="tab.name"
          :to="{ name: tab.name }"
          class="mx-1 flex min-h-12 flex-col items-center justify-center gap-1 rounded-xl text-[11px] font-semibold transition focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-brand"
          :class="route.name === tab.name ? 'bg-brand/10 text-brand' : 'text-tx-muted hover:text-tx-primary'"
          :aria-current="route.name === tab.name ? 'page' : undefined"
        >
          <svg v-if="tab.icon === 'home'" viewBox="0 0 24 24" class="size-5" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
            <path d="m3 10 9-7 9 7v10a1 1 0 0 1-1 1H4a1 1 0 0 1-1-1z" />
            <path d="M9 21v-7h6v7" />
          </svg>
          <svg v-else-if="tab.icon === 'search'" viewBox="0 0 24 24" class="size-5" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
            <circle cx="10.8" cy="10.8" r="6.8" />
            <path d="m16 16 5 5" />
          </svg>
          <svg v-else viewBox="0 0 24 24" class="size-5" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
            <circle cx="12" cy="8" r="4" />
            <path d="M4 21v-2a5 5 0 0 1 5-5h6a5 5 0 0 1 5 5v2" />
          </svg>
          <span>{{ tab.label }}</span>
        </RouterLink>
      </nav>
    </div>
  </div>
</template>
