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
        <span>{{ barber.distance_km.toFixed(1) }} km away</span>
      </p>

      <p v-if="barber.specialties.length" class="mt-1.5 line-clamp-2 text-[11px] text-tx-muted">
        {{ barber.specialties.join(' · ') }}
      </p>
      <p v-else class="mt-1.5 text-[11px] text-tx-muted">Specialties not provided</p>
    </div>
  </article>
</template>

<script setup lang="ts">
import type { NearbyBarber } from '@/transport/barber-discovery.contracts'

defineProps<{
  barber: NearbyBarber
}>()

const emit = defineEmits<{
  (event: 'open-profile', barber: NearbyBarber): void
}>()
</script>
