<template>
  <div
    class="fixed inset-0 z-50 flex items-end justify-center bg-black/75 px-4 backdrop-blur-sm sm:items-center sm:py-6"
    @click.self="emit('close')"
  >
    <section
      role="dialog"
      aria-modal="true"
      aria-labelledby="barber-profile-title"
      class="max-h-[88dvh] w-full max-w-md overflow-y-auto rounded-t-3xl border border-border-subtle bg-app-surface pb-6 sm:rounded-3xl"
    >
      <div class="relative">
        <img
          v-if="barber.profile_image_url"
          :src="barber.profile_image_url"
          :alt="barber.profile_image_alt || barber.display_name"
          class="aspect-[16/9] w-full object-cover"
        />
        <div
          v-else
          class="flex aspect-[16/9] w-full items-center justify-center bg-[#27272A] text-5xl font-bold text-tx-muted"
          aria-hidden="true"
        >
          {{ barber.display_name.trim().charAt(0).toUpperCase() }}
        </div>

        <button
          type="button"
          class="absolute end-3 top-3 grid size-10 place-items-center rounded-full bg-app-bg/85 text-lg text-tx-primary"
          :aria-label="t('client.discovery.card.closeBarberProfile')"
          @click="emit('close')"
        >
          ×
        </button>
      </div>

      <div class="p-5">
        <h2 id="barber-profile-title" dir="auto" class="text-xl font-bold text-tx-primary">
          {{ barber.display_name }}
        </h2>
        <p v-if="barber.business_name" dir="auto" class="mt-1 text-sm text-tx-secondary">
          {{ barber.business_name }}
        </p>

        <div class="mt-3 flex flex-wrap items-center gap-x-3 gap-y-1 text-sm">
          <span v-if="barber.distance_km !== null" class="text-tx-secondary">
            {{ t('client.discovery.card.nearestShopDistance', { distance: barber.distance_km.toFixed(1) }) }}
          </span>
          <span v-else class="text-tx-secondary">
            {{ t('client.discovery.card.providesHomeVisitsInArea') }}
          </span>
          <span v-if="barber.location_name" dir="auto" class="text-tx-muted">
            · {{ barber.location_name }}
          </span>
          <span
            v-if="barber.distance_km !== null && barber.work_arrangements.some((arrangement) => arrangement.kind === 'mobile_service_area')"
            class="text-tx-muted"
          >
            · {{ t('client.discovery.card.alsoOffersHomeVisits') }}
          </span>
        </div>
        <p v-if="barber.location_address" dir="auto" class="mt-2 text-xs leading-5 text-tx-muted">
          {{ barber.location_address }}
        </p>

        <div class="mt-4 flex flex-wrap gap-x-4 gap-y-2 text-xs text-tx-secondary">
          <span>{{ barber.rating === null ? t('client.discovery.card.ratingNotAvailable') : '★ ' + barber.rating.toFixed(1) + ' ' + t('client.discovery.card.ratingSuffix') }}</span>
          <span>{{ t('client.discovery.card.followers', { count: barber.follower_count }) }}</span>
          <span>
            {{ barber.available === null
              ? t('client.discovery.card.availabilityNotProvided')
              : barber.available
                ? t('client.discovery.card.availableNow')
                : t('client.discovery.card.notCurrentlyAvailable') }}
          </span>
        </div>

        <button
          type="button"
          class="mt-5 flex h-11 w-full items-center justify-center rounded-xl bg-brand px-4 text-sm font-bold text-app-bg transition disabled:cursor-not-allowed disabled:opacity-60"
          :disabled="followPending"
          @click="emit('toggle-follow')"
        >
          {{ followPending ? t('client.discovery.card.saving') : isFollowing ? t('client.discovery.card.followingUnfollow') : t('client.discovery.card.followBarber') }}
        </button>
        <p v-if="followError" class="mt-2 text-xs text-red-400" role="alert">
          {{ followError }}
        </p>

        <div v-if="barber.specialties.length" class="mt-5">
          <h3 class="text-sm font-bold text-tx-primary">{{ t('client.discovery.card.servicesAndSpecialties') }}</h3>
          <div class="mt-3 flex flex-wrap gap-2">
            <span
              v-for="service in barber.specialties"
              :key="service"
              class="rounded-full border border-border-subtle bg-app-bg px-3 py-2 text-xs font-medium text-tx-secondary"
            >
              {{ localizedSpecialtyName(service) }}
            </span>
          </div>
        </div>
        <p v-else class="mt-5 text-xs text-tx-muted">{{ t('client.discovery.card.specialtiesNotProvided') }}.</p>
      </div>
    </section>
  </div>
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
  (event: 'close'): void
  (event: 'toggle-follow'): void
}>()
</script>
