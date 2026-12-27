<template>
  <div
    class="fixed inset-0 z-40 flex items-end justify-center bg-black/75 px-4 pb-0 backdrop-blur-sm sm:items-center sm:pb-4"
    @click.self="emit('close')"
  >
    <section
      role="dialog"
      aria-modal="true"
      aria-labelledby="filter-sheet-title"
      class="max-h-[85dvh] w-full max-w-md overflow-y-auto rounded-t-3xl border border-border-subtle bg-app-surface p-5 pb-8 sm:rounded-3xl"
    >
      <div class="mb-5 flex items-center justify-between gap-4">
        <h2 id="filter-sheet-title" class="text-lg font-bold text-tx-primary">{{ title }}</h2>
        <button
          type="button"
          class="grid size-9 place-items-center rounded-full bg-[#27272A] text-tx-secondary"
          :aria-label="t('client.discovery.filterClose')"
          @click="emit('close')"
        >
          ✕
        </button>
      </div>

      <div class="space-y-6">
        <div v-if="includes('distance')">
          <h3 class="mb-3 text-sm font-semibold text-tx-primary">{{ t('client.discovery.searchDistance') }}</h3>
          <p class="mb-3 text-xs leading-5 text-tx-muted">
            {{ t('client.discovery.searchDistanceDescription') }}
          </p>
          <div class="grid grid-cols-4 gap-2">
            <button
              v-for="radius in searchRadii"
              :key="radius"
              type="button"
              class="rounded-xl border py-3 text-sm font-bold transition"
              :class="draftRadius === radius ? 'border-brand bg-brand/10 text-brand' : 'border-border-subtle text-tx-secondary'"
              :aria-pressed="draftRadius === radius"
              @click="emit('update:draft-radius', radius)"
            >
              {{ radius }} km
            </button>
          </div>
        </div>

        <div v-if="includes('services')">
          <h3 class="mb-3 text-sm font-semibold text-tx-primary">{{ t('client.discovery.card.servicesAndSpecialties') }}</h3>
          <p v-if="services.length === 0" class="text-xs leading-5 text-tx-muted">
            {{ t('client.discovery.noServices') }}
          </p>
          <div v-else class="flex flex-wrap gap-2">
            <button
              v-for="service in services"
              :key="service"
              type="button"
              class="rounded-xl border px-3 py-2.5 text-xs font-semibold transition"
              :class="draftServices.includes(service) ? 'border-brand bg-brand/10 text-brand' : 'border-border-subtle text-tx-secondary'"
              :aria-pressed="draftServices.includes(service)"
              @click="emit('toggle-service', service)"
            >
              {{ localizedSpecialtyName(service) }}
            </button>
          </div>
        </div>

        <div class="flex gap-3 pt-2">
          <button
            v-if="activeSheet === 'all'"
            type="button"
            class="h-12 flex-1 rounded-xl border border-border-subtle text-sm font-semibold text-tx-secondary"
            @click="emit('reset')"
          >
            {{ t('client.discovery.resetFilters') }}
          </button>
          <button type="button" class="h-12 flex-1 rounded-xl bg-brand text-sm font-bold text-app-bg" @click="emit('apply')">
            {{ t('client.discovery.applyFilters') }}
          </button>
        </div>
      </div>
    </section>
  </div>
</template>

<script setup lang="ts">
import { useI18n } from 'vue-i18n'
import type { FilterSheet, SearchRadiusKm } from '@/types/discovery'

const { t, locale } = useI18n()

const searchRadii: SearchRadiusKm[] = [3, 5, 10, 25]

const props = defineProps<{
  activeSheet: Exclude<FilterSheet, null>
  title: string
  draftRadius: SearchRadiusKm
  draftServices: string[]
  services: readonly string[]
  specialtyNames: Record<string, Record<string, string>>
}>()

const emit = defineEmits<{
  (event: 'close'): void
  (event: 'apply'): void
  (event: 'reset'): void
  (event: 'toggle-service', service: string): void
  (event: 'update:draft-radius', value: SearchRadiusKm): void
}>()

function localizedSpecialtyName(key: string): string {
  const names = props.specialtyNames[key]
  const translationKey = `client.barber.specialtyNames.${key}`
  const fallback = t(translationKey)
  return names?.[locale.value] ?? names?.en ??
    (fallback === translationKey
      ? key.replace(/[_-]+/g, ' ').replace(/\b[a-z]/g, (letter) => letter.toUpperCase())
      : fallback)
}

function includes(section: 'distance' | 'services') {
  return props.activeSheet === 'all' || props.activeSheet === section
}
</script>
