<template>
  <article class="overflow-hidden rounded-2xl border border-border-subtle bg-app-surface">
    <button
      type="button"
      class="relative block w-full text-left"
      :aria-label="`View ${barber.display_name}'s profile`"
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
        class="absolute bottom-2 left-2 max-w-[calc(100%-1rem)] truncate rounded-full bg-app-bg/85 px-2 py-1 text-[9px] font-semibold text-tx-primary"
      >
        {{ barber.business_name }}
      </span>
    </button>

    <div class="p-3">
      <button
        type="button"
        class="block max-w-full truncate text-left text-sm font-bold hover:text-brand"
        @click="emit('open-profile', barber)"
      >
        {{ barber.display_name }}
      </button>

      <p class="mt-1 flex items-center gap-1.5 text-[11px] text-tx-secondary">
        <span v-if="barber.distance_km !== null">{{ barber.distance_km.toFixed(1) }} km to nearest shop</span>
        <span v-else>Serves your area</span>
      </p>
      <p
        v-if="barber.work_arrangements.some((arrangement) => arrangement.kind === 'mobile_service_area') && barber.distance_km !== null"
        class="mt-1 text-[10px] text-tx-muted"
      >
        Also offers home visits
      </p>

      <div class="mt-2 flex flex-wrap gap-x-2 gap-y-1 text-[10px] text-tx-muted">
        <span>{{ barber.rating === null ? 'No rating yet' : '★ ' + barber.rating.toFixed(1) }}</span>
        <span>· {{ barber.follower_count }} followers</span>
        <span>· {{ barber.available === null ? 'Availability unknown' : barber.available ? 'Available' : 'Unavailable' }}</span>
      </div>

      <p v-if="barber.specialties.length" class="mt-1.5 line-clamp-2 text-[11px] text-tx-muted">
        {{ barber.specialties.join(' · ') }}
      </p>
      <p v-else class="mt-1.5 text-[11px] text-tx-muted">Specialties not provided</p>

      <button
        type="button"
        class="mt-3 flex h-9 w-full items-center justify-center rounded-lg border text-xs font-bold transition disabled:cursor-not-allowed disabled:opacity-60"
        :class="isFollowing ? 'border-brand bg-brand/10 text-brand' : 'border-[#3F3F46] text-tx-secondary hover:bg-[#27272A]'"
        :aria-pressed="isFollowing"
        :disabled="followPending"
        @click="emit('toggle-follow', barber)"
      >
        {{ followPending ? 'Saving…' : isFollowing ? 'Following · Unfollow' : 'Follow' }}
      </button>
      <p v-if="followError" class="mt-1 text-[10px] text-red-400" role="alert">
        {{ followError }}
      </p>
    </div>
  </article>
</template>

<script setup lang="ts">
import type { NearbyBarber } from '@/transport/barber-discovery.contracts'

defineProps<{
  barber: NearbyBarber
  isFollowing: boolean
  followPending: boolean
  followError: string | null
}>()

const emit = defineEmits<{
  (event: 'open-profile', barber: NearbyBarber): void
  (event: 'toggle-follow', barber: NearbyBarber): void
}>()
</script>
