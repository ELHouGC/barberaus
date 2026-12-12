<template>
  <div class="flex flex-1 flex-col bg-app-bg text-[#FAFAFA]">
    <div class="flex-1 px-4 pb-28 pt-5">
      <OnboardingStepHeader step-label="Step 3 of 3" layout="compact" />

      <header class="mt-6">
        <h1 class="text-2xl font-bold tracking-[-0.025em]">Find Barbers in Your Area</h1>
        <p class="mt-2 text-sm leading-6 text-tx-secondary">
          Set your search area, explore nearby talent, and follow anyone you like.
        </p>
      </header>

      <SearchAreaCard
        :city="onboardingStore.city"
        :query="locationQuery"
        :has-verified-coordinates="onboardingStore.latitude !== null && onboardingStore.longitude !== null"
        :location-status="locationStatus"
        :suggested-location="suggestedLocation"
        :location-search-suggestions="locationSearchSuggestions"
        :location-search-status="locationSearchStatus"
        :selected-location-suggestion="selectedLocationSuggestion"
        @update:query="handleManualCityChange"
        @change-area="beginLocationChange"
        @detect-location="detectLocation"
        @use-suggested-location="confirmSuggestedLocation"
        @select-location-suggestion="selectLocationSuggestion"
        @use-manual-entry="useManualLocationText"
        @confirm-location="handleManualLocationApply"
      />

      <div class="mt-7 flex items-end justify-between gap-4">
        <div>
          <h2 class="text-lg font-bold tracking-[-0.02em]">Suggested for you</h2>
          <p class="mt-1 text-xs text-tx-muted">Demo profiles for UI development</p>
        </div>
      </div>

      <DiscoveryFilterChips
        :search-radius-km="onboardingStore.searchRadiusKm"
        :min-rating="activeFilters.minRating.value"
        :selected-services-count="activeFilters.selectedServices.value.length"
        :available-only="activeFilters.availableOnly.value"
        :active-filter-count="activeFilterCount"
        @open-filter="openFilter"
      />

      <div v-if="filteredBarbers.length" class="mt-4 grid grid-cols-2 gap-3">
        <BarberCard
          v-for="barber in filteredBarbers"
          :key="barber.id"
          :barber="barber"
          :followed="isFollowed(barber.id)"
          @open-profile="openBarberProfile"
          @toggle-follow="toggleFollow"
        />
      </div>

      <div
        v-else
        class="mt-4 rounded-2xl border border-border-subtle bg-app-surface px-5 py-8 text-center"
      >
        <h3 class="text-sm font-bold text-tx-primary">No barbers match these filters</h3>
        <p class="mt-2 text-xs leading-5 text-tx-secondary">
          Try a wider search distance or remove some filters.
        </p>
        <button
          type="button"
          class="mt-4 rounded-xl bg-brand px-4 py-2.5 text-xs font-bold text-app-bg"
          @click="resetFilters"
        >
          Reset filters
        </button>
      </div>

      <p class="mt-4 text-center text-[10px] text-tx-muted">
        Illustrative profiles only — live barber results aren't connected yet.
      </p>
    </div>

    <BottomAction @click="emit('next')">Continue</BottomAction>

    <Teleport to="body">
      <BarberProfileSheet
        v-if="selectedBarber"
        :barber="selectedBarber"
        :followed="isFollowed(selectedBarber.id)"
        @close="closeBarberProfile"
        @toggle-follow="toggleFollow"
      />

      <div
        v-if="toastMessage"
        role="status"
        aria-live="polite"
        class="fixed bottom-24 left-1/2 z-[70] w-max max-w-[calc(100%-2rem)] -translate-x-1/2 rounded-xl border border-border-subtle bg-[#27272A] px-4 py-3 text-sm font-medium text-tx-primary shadow-xl"
      >
        {{ toastMessage }}
      </div>

      <DiscoveryFiltersSheet
        v-if="activeSheet"
        :active-sheet="activeSheet"
        :title="activeSheetTitle"
        :manual-city="locationQuery"
        :location-search-status="locationSearchStatus"
        :selected-location-suggestion="selectedLocationSuggestion"
        :draft-radius="draftFilters.draftRadius.value"
        :draft-min-rating="draftFilters.draftMinRating.value"
        :draft-services="draftFilters.draftServices.value"
        :draft-available-only="draftFilters.draftAvailableOnly.value"
        :services="availableServices"
        @close="handleCloseFilter"
        @apply="applyFilters"
        @reset="resetFilters"
        @apply-location="handleManualLocationApply"
        @toggle-service="toggleDraftService"
        @update:manual-city="handleManualCityChange"
        @update:draft-radius="draftFilters.draftRadius.value = $event"
        @update:draft-min-rating="draftFilters.draftMinRating.value = $event"
        @update:draft-available-only="draftFilters.draftAvailableOnly.value = $event"
      />

      <LocationServicesDialog
        v-if="locationServicesDialogOpen"
        :is-opening="isOpeningLocationSettings"
        :error-message="locationSettingsError"
        @open-settings="handleOpenLocationSettings"
        @close="locationServicesDialogOpen = false"
      />
    </Teleport>
  </div>
</template>

<script setup lang="ts">
import { onMounted, onBeforeUnmount, ref } from 'vue'
import BottomAction from '@/components/onboarding/BottomAction.vue'
import OnboardingStepHeader from '@/components/onboarding/OnboardingStepHeader.vue'
import BarberCard from '@/components/onboarding/discovery/BarberCard.vue'
import BarberProfileSheet from '@/components/onboarding/discovery/BarberProfileSheet.vue'
import DiscoveryFilterChips from '@/components/onboarding/discovery/DiscoveryFilterChips.vue'
import DiscoveryFiltersSheet from '@/components/onboarding/discovery/DiscoveryFiltersSheet.vue'
import LocationServicesDialog from '@/components/onboarding/discovery/LocationServicesDialog.vue'
import SearchAreaCard from '@/components/onboarding/discovery/SearchAreaCard.vue'
import { useBarberFilters, availableServices } from '@/composables/discovery/useBarberFilters'
import { demoBarbers } from '@/data/demoBarbers'
import { getCurrentDeviceLocation } from '@/composables/useLocation'
import { locationApi } from '@/transport/location.api'
import type {
  LocationSearchSuggestion,
  LocationSearchStatus,
  ReverseLocationResponse,
} from '@/transport/location.contracts'
import { openLocationSettings } from 'tauri-plugin-location-settings-api'
import { useOnboardingStore } from '@/stores/onboarding.store'
import type { DemoBarber, LocationStatus } from '@/types/discovery'

const emit = defineEmits<{
  (event: 'next'): void
}>()

const onboardingStore = useOnboardingStore()
const {
  activeSheet,
  activeSheetTitle,
  activeFilterCount,
  activeFilters,
  draftFilters,
  filteredBarbers,
  openFilter,
  closeFilter,
  toggleDraftService,
  applyFilters,
  resetFilters,
  isFollowed,
} = useBarberFilters()

const locationQuery = ref(onboardingStore.city)
const locationServicesDialogOpen = ref(false)
const locationStatus = ref<LocationStatus>('idle')
const suggestedLocation = ref<ReverseLocationResponse | null>(null)
const pendingCoordinates = ref<{ latitude: number; longitude: number } | null>(null)
const locationSearchSuggestions = ref<LocationSearchSuggestion[]>([])
const locationSearchStatus = ref<LocationSearchStatus>('idle')
const selectedLocationSuggestion = ref<LocationSearchSuggestion | null>(null)
let locationSearchTimeout: ReturnType<typeof setTimeout> | undefined
let locationSearchRequestId = 0
let locationRequestId = 0
const isOpeningLocationSettings = ref(false)
const locationSettingsError = ref<string | null>(null)
const selectedBarber = ref<DemoBarber | null>(null)
const toastMessage = ref<string | null>(null)

let waitingForSettingsReturn = false
let toastTimeout: ReturnType<typeof setTimeout> | undefined

onMounted(() => {
  document.addEventListener('visibilitychange', handleVisibilityChange)
})

onBeforeUnmount(() => {
  document.removeEventListener('visibilitychange', handleVisibilityChange)
  if (locationSearchTimeout) clearTimeout(locationSearchTimeout)
  locationSearchRequestId += 1
  locationRequestId += 1
  if (toastTimeout) clearTimeout(toastTimeout)
})

async function detectLocation() {
  if (locationStatus.value === 'requesting') return

  const requestId = ++locationRequestId
  clearLocationSearchState()
  suggestedLocation.value = null
  pendingCoordinates.value = null
  locationStatus.value = 'requesting'

  try {
    const result = await getCurrentDeviceLocation()
    if (requestId !== locationRequestId) return

    if (result.status === 'permission-denied') {
      locationStatus.value = 'denied'
      return
    }

    if (result.status === 'services-disabled') {
      locationStatus.value = 'disabled'
      locationServicesDialogOpen.value = true
      return
    }

    if (result.status === 'unavailable') {
      locationStatus.value = 'unavailable'
      return
    }

    const resolved = await locationApi.reverseGeocode({
      latitude: result.latitude,
      longitude: result.longitude,
    })
    if (requestId !== locationRequestId) return

    if (!resolved.success) {
      locationStatus.value = 'unresolved'
      return
    }

    pendingCoordinates.value = {
      latitude: result.latitude,
      longitude: result.longitude,
    }
    suggestedLocation.value = resolved.data
    locationQuery.value =
      resolved.data.locality ||
      resolved.data.district ||
      resolved.data.region ||
      resolved.data.country ||
      resolved.data.display_name
    locationStatus.value = 'success'
  } catch (error) {
    if (requestId !== locationRequestId) return
    console.error('[onboarding] Location resolution failed:', error)
    locationStatus.value = 'unresolved'
  }
}

async function handleOpenLocationSettings() {
  if (isOpeningLocationSettings.value) return

  isOpeningLocationSettings.value = true
  locationSettingsError.value = null

  try {
    await openLocationSettings()
    waitingForSettingsReturn = true
    locationServicesDialogOpen.value = false
  } catch (error) {
    console.error('[onboarding] Unable to open device settings:', error)
    locationSettingsError.value =
      'Could not open Settings. Please open your device settings manually.'
  } finally {
    isOpeningLocationSettings.value = false
  }
}

function handleVisibilityChange() {
  if (document.visibilityState !== 'visible' || !waitingForSettingsReturn) return

  waitingForSettingsReturn = false
  if (locationStatus.value === 'disabled') void detectLocation()
}

function handleManualCityChange(value: string) {
  locationQuery.value = value
  selectedLocationSuggestion.value = null
  locationSearchSuggestions.value = []
  locationSearchStatus.value = 'idle'

  // Manual editing wins over an in-flight or still-unconfirmed GPS lookup.
  locationRequestId += 1
  suggestedLocation.value = null
  pendingCoordinates.value = null
  if (locationStatus.value !== 'idle') locationStatus.value = 'idle'

  if (locationSearchTimeout) clearTimeout(locationSearchTimeout)

  // Invalidate an in-flight request immediately so stale results cannot
  // replace suggestions for the user's newer input.
  const requestId = ++locationSearchRequestId
  const query = value.trim()

  if (query.length < 3) {
    locationSearchStatus.value = 'idle'
    return
  }

  locationSearchTimeout = setTimeout(() => {
    void searchLocationSuggestions(query, requestId)
  }, 400)
}

async function searchLocationSuggestions(query: string, requestId: number) {
  locationSearchStatus.value = 'searching'

  try {
    const response = await locationApi.search({ query })

    if (
      requestId !== locationSearchRequestId ||
      locationQuery.value.trim() !== query
    ) {
      return
    }

    if (!response.success) {
      locationSearchSuggestions.value = []
      locationSearchStatus.value = 'unavailable'
      return
    }

    locationSearchSuggestions.value = response.data
    locationSearchStatus.value = 'results'
  } catch (error) {
    if (requestId !== locationSearchRequestId) return
    console.warn('[onboarding] Location search failed:', error)
    locationSearchSuggestions.value = []
    locationSearchStatus.value = 'unavailable'
  }
}

function selectLocationSuggestion(suggestion: LocationSearchSuggestion) {
  if (locationSearchTimeout) {
    clearTimeout(locationSearchTimeout)
    locationSearchTimeout = undefined
  }

  locationSearchRequestId += 1
  selectedLocationSuggestion.value = suggestion
  locationQuery.value =
    suggestion.name ||
    suggestion.locality ||
    suggestion.display_name.split(',')[0]?.trim() ||
    suggestion.display_name
  locationSearchSuggestions.value = []
  locationSearchStatus.value = 'results'
}

function useManualLocationText() {
  clearLocationSearchState()
}

function beginLocationChange() {
  locationRequestId += 1
  locationQuery.value = onboardingStore.city
  clearLocationSearchState()
  suggestedLocation.value = null
  pendingCoordinates.value = null
  locationStatus.value = 'idle'
}

function clearLocationSearchState() {
  if (locationSearchTimeout) {
    clearTimeout(locationSearchTimeout)
    locationSearchTimeout = undefined
  }

  locationSearchRequestId += 1
  locationSearchSuggestions.value = []
  selectedLocationSuggestion.value = null
  locationSearchStatus.value = 'idle'
}

function handleCloseFilter() {
  clearLocationSearchState()
  closeFilter()
}

function handleManualLocationApply() {
  locationRequestId += 1
  const selected = selectedLocationSuggestion.value

  if (selected) {
    // These are Nominatim's returned place-centroid coordinates, not device GPS.
    const city =
      selected.name ||
      selected.locality ||
      selected.display_name.split(',')[0]?.trim() ||
      selected.display_name

    onboardingStore.setCity(city)
    onboardingStore.setCoordinates(selected.latitude, selected.longitude)
    locationQuery.value = city
    clearLocationSearchState()
    suggestedLocation.value = null
    pendingCoordinates.value = null
    locationStatus.value = 'idle'
    closeFilter()
    return
  }

  // A free-text area is intentionally not geocoded and must clear old coordinates.
  const city = locationQuery.value.trim()
  if (!city) return

  onboardingStore.setCity(city)
  locationQuery.value = city
  clearLocationSearchState()
  suggestedLocation.value = null
  pendingCoordinates.value = null
  locationStatus.value = 'idle'
  closeFilter()
}

function confirmSuggestedLocation() {
  const suggestion = suggestedLocation.value
  const coordinates = pendingCoordinates.value
  if (!suggestion || !coordinates) return

  const city =
    suggestion.locality ||
    suggestion.district ||
    suggestion.region ||
    suggestion.country ||
    suggestion.display_name

  // setCity intentionally clears stale coordinates, so set the confirmed
  // GPS coordinates immediately afterwards.
  onboardingStore.setCity(city)
  onboardingStore.setCoordinates(
    coordinates.latitude,
    coordinates.longitude,
  )
  locationQuery.value = city

  suggestedLocation.value = null
  pendingCoordinates.value = null
  locationStatus.value = 'idle'
  clearLocationSearchState()
}

function openBarberProfile(barber: DemoBarber) {
  selectedBarber.value = barber
}

function closeBarberProfile() {
  selectedBarber.value = null
}

function toggleFollow(barberId: string) {
  const barber = demoBarbers.find((item) => item.id === barberId)
  if (!barber) return

  const wasFollowed = isFollowed(barberId)
  onboardingStore.toggleFollowedBarber(barberId)
  showToast(wasFollowed ? `Unfollowed ${barber.name}` : `You're now following ${barber.name}`)
}

function showToast(message: string) {
  toastMessage.value = message
  if (toastTimeout) clearTimeout(toastTimeout)

  toastTimeout = setTimeout(() => {
    toastMessage.value = null
    toastTimeout = undefined
  }, 2500)
}
</script>
