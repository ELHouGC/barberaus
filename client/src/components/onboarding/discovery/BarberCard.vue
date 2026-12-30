<template>
  <article class="overflow-hidden rounded-2xl border border-border-subtle bg-app-surface">
    <button
      type="button"
      class="relative block w-full text-start"
      :aria-label="t('client.discovery.card.viewProfile', { name: barber.display_name })"
      @click="emit('open-profile', barber)"
    >
      <img
        v-if="barber.profile_image_url"
        :src="barber.profile_image_url"
        :alt="barber.profile_image_alt || barber.display_name"
        class="aspect-[4/4.3] w-full object-cover"
        loading="lazy"
      />
      <div
        v-else
        class="flex aspect-[4/4.3] w-full items-center justify-center bg-[#27272A] text-4xl font-bold text-tx-muted"
        aria-hidden="true"
      >
        {{ barber.display_name.trim().charAt(0).toUpperCase() }}
      </div>
      <span
        v-if="barber.business_name"
        class="absolute bottom-2 start-2 max-w-[calc(100%-1rem)] truncate rounded-full bg-app-bg/85 px-2 py-1 text-[9px] font-semibold text-tx-primary"
      >
        <span dir="auto">{{ barber.business_name }}</span>
      </span>
    </button>

    <div class="p-3">
      <button
        type="button"
        dir="auto"
        class="block max-w-full truncate text-start text-sm font-bold hover:text-brand"
        @click="emit('open-profile', barber)"
      >
        {{ barber.display_name }}
      </button>

      <p class="mt-1 flex items-center gap-1.5 text-[11px] text-tx-secondary">
        <span v-if="barber.distance_km !== null">
          {{ t('client.discovery.card.nearestShopDistance', { distance: barber.distance_km.toFixed(1) }) }}
        </span>
        <span v-else>
          {{ t('client.discovery.card.servesYourArea') }}
        </span>
      </p>
      <p
        v-if="barber.work_arrangements.some((arrangement) => arrangement.kind === 'mobile_service_area') && barber.distance_km !== null"
        class="mt-1 text-[10px] text-tx-muted"
      >
        Also offers home visits
      </p>

      <div class="mt-2 flex flex-wrap gap-x-2 gap-y-1 text-[10px] text-tx-muted">
        <span>{{ barber.rating === null ? t('client.discovery.card.noRating') : '★ ' + barber.rating.toFixed(1) }}</span>
        <span>· {{ t('client.discovery.card.followers', { count: barber.follower_count }) }}</span>
        <span>· {{ barber.available === null ? t('client.discovery.card.availabilityUnknown') : barber.available ? t('client.discovery.card.available') : t('client.discovery.card.unavailable') }}</span>
      </div>

      <p v-if="barber.specialties.length" class="mt-1.5 line-clamp-2 text-[11px] text-tx-muted">
        {{ barber.specialties.map(localizedSpecialtyName).join(' · ') }}
      </p>
      <p v-else class="mt-1.5 text-[11px] text-tx-muted">{{ t('client.discovery.card.specialtiesNotProvided') }}</p>

      <button
        type="button"
        class="mt-3 flex h-9 w-full items-center justify-center rounded-lg border text-xs font-bold transition disabled:cursor-not-allowed disabled:opacity-60"
        :class="isFollowing ? 'border-brand bg-brand/10 text-brand' : 'border-[#3F3F46] text-tx-secondary hover:bg-[#27272A]'"
        :aria-pressed="isFollowing"
        :disabled="followPending"
        @click="emit('toggle-follow', barber)"
      >
        {{ followPending ? t('client.discovery.card.saving') : isFollowing ? t('client.discovery.card.followingUnfollow') : t('client.discovery.card.follow') }}
      </button>
      <p v-if="followError" class="mt-1 text-[10px] text-red-400" role="alert">
        {{ followError }}
      </p>
    </div>
  </article>
</template>

<script setup lang="ts">
import { useI18n } from 'vue-i18n'
import type { NearbyBarber } from '@/transport/barber-discovery.contracts'

const props = defineProps<{
  barber: NearbyBarber
  specialtyNames: Record<string, Record<string, string>>
  isFollowing: boolean
  followPending: boolean
  followError: string | null
}>()

const { t, locale } = useI18n()

function localizedSpecialtyName(key: string): string {
  const names = props.specialtyNames[key]
  const translationKey = `client.barber.specialtyNames.${key}`
  const fallback = t(translationKey)
  return names?.[locale.value] ?? names?.en ??
    (fallback === translationKey
      ? key.replace(/[_-]+/g, ' ').replace(/\b[a-z]/g, (letter) => letter.toUpperCase())
      : fallback)
}

const emit = defineEmits<{
  (event: 'open-profile', barber: NearbyBarber): void
  (event: 'toggle-follow', barber: NearbyBarber): void
}>()
</script>
