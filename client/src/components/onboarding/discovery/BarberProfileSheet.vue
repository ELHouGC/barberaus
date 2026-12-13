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
          class="absolute right-3 top-3 grid size-10 place-items-center rounded-full bg-app-bg/85 text-lg text-tx-primary"
          aria-label="Close barber profile"
          @click="emit('close')"
        >
          ×
        </button>
      </div>

      <div class="p-5">
        <h2 id="barber-profile-title" class="text-xl font-bold text-tx-primary">
          {{ barber.display_name }}
        </h2>
        <p v-if="barber.business_name" class="mt-1 text-sm text-tx-secondary">
          {{ barber.business_name }}
        </p>

        <div class="mt-3 flex flex-wrap items-center gap-x-3 gap-y-1 text-sm">
          <span class="text-tx-secondary">{{ barber.distance_km.toFixed(1) }} km away</span>
          <span v-if="barber.location_name" class="text-tx-muted">· {{ barber.location_name }}</span>
        </div>
        <p v-if="barber.location_address" class="mt-2 text-xs leading-5 text-tx-muted">
          {{ barber.location_address }}
        </p>

        <div v-if="barber.specialties.length" class="mt-5">
          <h3 class="text-sm font-bold text-tx-primary">Services and specialties</h3>
          <div class="mt-3 flex flex-wrap gap-2">
            <span
              v-for="service in barber.specialties"
              :key="service"
              class="rounded-full border border-border-subtle bg-app-bg px-3 py-2 text-xs font-medium text-tx-secondary"
            >
              {{ service }}
            </span>
          </div>
        </div>
      </div>
    </section>
  </div>
</template>

<script setup lang="ts">
import type { NearbyBarber } from '@/transport/barber-discovery.contracts'

defineProps<{
  barber: NearbyBarber
}>()

const emit = defineEmits<{
  (event: 'close'): void
}>()
</script>
