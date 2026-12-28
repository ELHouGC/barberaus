<template>
  <div class="flex flex-1 flex-col bg-app-bg text-[#FAFAFA]">
    <div class="flex-1 px-4 pt-5" :class="props.mode === 'onboarding' ? 'pb-28' : 'pb-8'">
      <OnboardingStepHeader
        v-if="props.mode === 'onboarding'"
        :step-label="t('onboarding.steps.discovery')"
        layout="compact"
      />

      <header :class="props.mode === 'onboarding' ? 'mt-6' : ''">
        <h1 class="text-2xl font-bold tracking-[-0.025em]">
          {{ props.mode === 'onboarding' ? t('client.discovery.onboardingTitle') : t('client.discovery.clientTitle') }}
        </h1>
        <p class="mt-2 text-sm leading-6 text-tx-secondary">
          {{ t('client.discovery.intro') }}
        </p>
      </header>

      <SearchAreaCard
        :city="confirmedLocation?.city ?? manualAreaLabel"
        :query="locationQuery"
        :has-verified-coordinates="confirmedLocation !== null"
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

      <section class="mt-7">
        <div class="flex items-end justify-between gap-4">
          <div>
            <h2 class="text-lg font-bold tracking-[-0.02em]">{{ t('client.discovery.nearbyTitle') }}</h2>
            <p class="mt-1 text-xs text-tx-muted">
              {{ confirmedLocation ? t('client.discovery.withinDistance', { distance: searchRadiusKm, city: confirmedLocation.city }) : t('client.discovery.selectPlaceFirst') }}
            </p>
          </div>
          <span
            v-if="barberSearchStatus === 'loaded' && nearbyBarbers.length > 0"
            class="text-xs text-tx-muted"
          >
            {{ t('client.discovery.barberCount', { count: nearbyBarbers.length }) }}
          </span>
        </div>

        <DiscoveryFilterChips
          v-if="confirmedLocation"
          :search-radius-km="searchRadiusKm"
          :selected-services-count="activeFilters.selectedServices.value.length"
          :active-filter-count="activeFilterCount"
          @open-filter="openFilter"
        />

        <div
          v-if="!confirmedLocation"
          class="mt-4 rounded-2xl border border-border-subtle bg-app-surface px-5 py-8 text-center"
        >
          <h3 class="text-sm font-bold text-tx-primary">{{ t('client.discovery.choosePlaceTitle') }}</h3>
          <p class="mt-2 text-xs leading-5 text-tx-secondary">
            {{ t('client.discovery.choosePlaceDescription') }}
          </p>
          <p v-if="locationMessage" class="mt-3 text-xs leading-5 text-amber-300">
            {{ locationMessage }}
          </p>
        </div>

        <div
          v-else-if="barberSearchStatus === 'loading'"
          class="mt-4 rounded-2xl border border-border-subtle bg-app-surface px-5 py-8 text-center"
          role="status"
        >
          <div class="mx-auto size-6 animate-spin rounded-full border-2 border-border-subtle border-t-brand" />
          <p class="mt-3 text-sm font-semibold text-tx-primary">{{ t('client.discovery.findingNearby') }}</p>
          <p class="mt-1 text-xs text-tx-muted">{{ t('client.discovery.searchingWithin', { distance: searchRadiusKm }) }}</p>
        </div>

        <div
          v-else-if="barberSearchStatus === 'error'"
          class="mt-4 rounded-2xl border border-border-subtle bg-app-surface px-5 py-8 text-center"
          role="alert"
        >
          <h3 class="text-sm font-bold text-tx-primary">{{ t('client.discovery.loadFailedTitle') }}</h3>
          <p class="mt-2 text-xs leading-5 text-tx-secondary">
            {{ barberSearchError || t('client.discovery.searchFailed') }}
          </p>
          <button
            type="button"
            class="mt-4 rounded-xl bg-brand px-4 py-2.5 text-xs font-bold text-app-bg"
            @click="loadNearbyBarbers"
          >
            {{ t('client.discovery.tryAgain') }}
          </button>
        </div>

        <div
          v-else-if="barberSearchStatus === 'empty'"
          class="mt-4 rounded-2xl border border-border-subtle bg-app-surface px-5 py-8 text-center"
        >
          <h3 class="text-sm font-bold text-tx-primary">{{ t('client.discovery.noBarbersTitle') }}</h3>
          <p class="mt-2 text-xs leading-5 text-tx-secondary">
            {{ t('client.discovery.noBarbersDescription', { distance: searchRadiusKm }) }}
          </p>
        </div>

        <template v-else-if="barberSearchStatus === 'loaded'">
          <div v-if="filteredBarbers.length" class="mt-4 grid grid-cols-2 gap-3">
            <BarberCard
              v-for="barber in filteredBarbers"
              :key="barber.barber_id"
              :barber="barber"
              :specialty-names="specialtyNames"
              :is-following="onboardingStore.followedBarberIds.includes(barber.barber_id)"
              :follow-pending="followPendingBarberId === barber.barber_id"
              :follow-error="followErrorBarberId === barber.barber_id ? followActionError : null"
              @open-profile="openBarberProfile"
              @toggle-follow="toggleBarberFollow"
            />
          </div>

          <div
            v-else
            class="mt-4 rounded-2xl border border-border-subtle bg-app-surface px-5 py-8 text-center"
          >
            <h3 class="text-sm font-bold text-tx-primary">{{ t('client.discovery.noServiceMatchTitle') }}</h3>
            <p class="mt-2 text-xs leading-5 text-tx-secondary">
              {{ t('client.discovery.noServiceMatchDescription') }}
            </p>
            <button
              type="button"
              class="mt-4 rounded-xl bg-brand px-4 py-2.5 text-xs font-bold text-app-bg"
              @click="resetFilters"
            >
              {{ t('client.discovery.clearServiceFilters') }}
            </button>
          </div>
        </template>
      </section>
    </div>

    <BottomAction v-if="props.mode === 'onboarding'" @click="emit('next')">{{ t('client.discovery.continue') }}</BottomAction>

    <Teleport to="body">
      <BarberProfileSheet
        v-if="selectedBarber"
        :barber="selectedBarber"
        :specialty-names="specialtyNames"
        :is-following="onboardingStore.followedBarberIds.includes(selectedBarber.barber_id)"
        :follow-pending="followPendingBarberId === selectedBarber.barber_id"
        :follow-error="followErrorBarberId === selectedBarber.barber_id ? followActionError : null"
        @toggle-follow="toggleSelectedBarberFollow"
        @close="closeBarberProfile"
      />

      <DiscoveryFiltersSheet
        v-if="activeSheet"
        :active-sheet="activeSheet"
        :title="localizedFilterTitle"
        :draft-radius="draftFilters.draftRadius.value"
        :draft-services="draftFilters.draftServices.value"
        :services="availableServices"
          :specialty-names="specialtyNames"
        @close="handleCloseFilter"
        @apply="applyFilters"
        @reset="resetFilters"
        @toggle-service="toggleDraftService"
        @update:draft-radius="draftFilters.draftRadius.value = $event"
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
import { computed, onBeforeUnmount, onMounted, ref, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import BottomAction from '@/components/onboarding/BottomAction.vue'
import OnboardingStepHeader from '@/components/onboarding/OnboardingStepHeader.vue'
import BarberCard from '@/components/onboarding/discovery/BarberCard.vue'
import BarberProfileSheet from '@/components/onboarding/discovery/BarberProfileSheet.vue'
import DiscoveryFilterChips from '@/components/onboarding/discovery/DiscoveryFilterChips.vue'
import DiscoveryFiltersSheet from '@/components/onboarding/discovery/DiscoveryFiltersSheet.vue'
import LocationServicesDialog from '@/components/onboarding/discovery/LocationServicesDialog.vue'
import SearchAreaCard from '@/components/onboarding/discovery/SearchAreaCard.vue'
import { useBarberFilters } from '@/composables/discovery/useBarberFilters'
import { getCurrentDeviceLocation } from '@/composables/useLocation'
import { barberDiscoveryApi } from '@/transport/barber-discovery.api'
import { profileApi } from '@/transport/profile.api'
import { barberProfileApi } from '@/transport/barber-profile.api'
import type {
  BarberSearchStatus,
  NearbyBarber,
} from '@/transport/barber-discovery.contracts'
import { locationApi } from '@/transport/location.api'
import type {
  LocationSearchSuggestion,
  LocationSearchStatus,
  ReverseLocationResponse,
} from '@/transport/location.contracts'
import { openLocationSettings } from 'tauri-plugin-location-settings-api'
import { useOnboardingStore } from '@/stores/onboarding.store'
import { useClientProfileStore } from '@/stores/client-profile.store'
import type { LocationStatus } from '@/types/discovery'

const { t } = useI18n()

const props = withDefaults(defineProps<{ mode?: 'onboarding' | 'client' }>(), {
  mode: 'onboarding',
})

const emit = defineEmits<{
  (event: 'next'): void
}>()

const onboardingStore = useOnboardingStore()
const clientProfileStore = useClientProfileStore()

// Discovery coordinates are deliberately transient. Clear any previous area
// whenever this view is entered; no client position is written to the profile.
onboardingStore.setCity('')

const locationQuery = ref('')
const manualAreaLabel = ref('')
const confirmedLocation = ref<{
  city: string
  latitude: number
  longitude: number
} | null>(null)
const locationMessage = ref<string | null>(null)
const locationServicesDialogOpen = ref(false)
const locationStatus = ref<LocationStatus>('idle')
const suggestedLocation = ref<ReverseLocationResponse | null>(null)
const pendingCoordinates = ref<{ latitude: number; longitude: number } | null>(null)
const locationSearchSuggestions = ref<LocationSearchSuggestion[]>([])
const locationSearchStatus = ref<LocationSearchStatus>('idle')
const selectedLocationSuggestion = ref<LocationSearchSuggestion | null>(null)

const nearbyBarbers = ref<NearbyBarber[]>([])
const specialtyNames = ref<Record<string, Record<string, string>>>({})
const barberSearchStatus = ref<BarberSearchStatus>('idle')
const barberSearchError = ref<string | null>(null)
let barberSearchRequestId = 0
let locationSearchTimeout: ReturnType<typeof setTimeout> | undefined
let locationSearchRequestId = 0
let locationRequestId = 0

const isOpeningLocationSettings = ref(false)
const locationSettingsError = ref<string | null>(null)
const selectedBarber = ref<NearbyBarber | null>(null)
const followPendingBarberId = ref<string | null>(null)
const followErrorBarberId = ref<string | null>(null)
const followActionError = ref<string | null>(null)
let waitingForSettingsReturn = false

const {
  searchRadiusKm,
  activeSheet,
  activeFilterCount,
  activeFilters,
  draftFilters,
  availableServices,
  filteredBarbers,
  openFilter,
  closeFilter,
  toggleDraftService,
  applyFilters,
  resetFilters,
} = useBarberFilters(nearbyBarbers)

const localizedFilterTitle = computed(() => {
  switch (activeSheet.value) {
    case 'distance': return t('client.discovery.filterDistanceTitle')
    case 'services': return t('client.discovery.filterServicesTitle')
    case 'all': return t('client.discovery.filterAllTitle')
    default: return ''
  }
})

watch(
  searchRadiusKm,
  () => {
    // Radius changes are applied only after the user confirms the filter sheet.
    if (confirmedLocation.value) void loadNearbyBarbers()
  },
)

onMounted(() => {
  document.addEventListener('visibilitychange', handleVisibilityChange)
  void clientProfileStore.restoreForCurrentSession()
  void loadSpecialtyNames()
})

onBeforeUnmount(() => {
  document.removeEventListener('visibilitychange', handleVisibilityChange)
  if (locationSearchTimeout) clearTimeout(locationSearchTimeout)
  locationSearchRequestId += 1
  locationRequestId += 1
  barberSearchRequestId += 1
})

async function loadSpecialtyNames(): Promise<void> {
  try {
    const response = await barberProfileApi.listSpecialties()
    if (!response.success) return

    specialtyNames.value = Object.fromEntries(
      response.data.map((specialty) => [specialty.specialty_key, specialty.display_name]),
    )
  } catch (error) {
    // Discovery remains usable with stable keys if the optional label catalog is unavailable.
    console.warn('[discovery] Specialty labels could not be loaded:', error)
  }
}

async function detectLocation() {
  if (locationStatus.value === 'requesting') return

  const requestId = ++locationRequestId
  clearLocationSearchState()
  clearConfirmedLocation()
  locationMessage.value = null
  manualAreaLabel.value = ''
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
      t('client.discovery.settingsOpenFailed')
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
  manualAreaLabel.value = ''

  // Editing the input invalidates the previous confirmed search area immediately.
  locationRequestId += 1
  clearConfirmedLocation()
  suggestedLocation.value = null
  pendingCoordinates.value = null
  locationMessage.value = null
  if (locationStatus.value !== 'idle') locationStatus.value = 'idle'

  if (locationSearchTimeout) clearTimeout(locationSearchTimeout)

  // Invalidate in-flight suggestions before scheduling a request for new text.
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
  locationMessage.value = null
}

function useManualLocationText() {
  clearLocationSearchState()
  selectedLocationSuggestion.value = null
  locationMessage.value =
    t('client.location.manualDistanceInfo')
}

function beginLocationChange() {
  locationRequestId += 1
  locationQuery.value = confirmedLocation.value?.city || manualAreaLabel.value || locationQuery.value
  manualAreaLabel.value = ''
  clearConfirmedLocation()
  clearLocationSearchState()
  suggestedLocation.value = null
  pendingCoordinates.value = null
  locationMessage.value = null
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

function clearConfirmedLocation() {
  confirmedLocation.value = null
  nearbyBarbers.value = []
  barberSearchError.value = null
  barberSearchStatus.value = 'idle'
  barberSearchRequestId += 1
  selectedBarber.value = null
}

function handleCloseFilter() {
  closeFilter()
}

function handleManualLocationApply() {
  locationRequestId += 1
  const selected = selectedLocationSuggestion.value

  if (selected) {
    const city =
      selected.name ||
      selected.locality ||
      selected.display_name.split(',')[0]?.trim() ||
      selected.display_name

    confirmSearchLocation(city, selected.latitude, selected.longitude)
    clearLocationSearchState()
    suggestedLocation.value = null
    pendingCoordinates.value = null
    locationStatus.value = 'idle'
    return
  }

  // Free text remains a helpful label but has no fabricated coordinates.
  const city = locationQuery.value.trim()
  if (!city) return

  clearConfirmedLocation()
  locationQuery.value = city
  manualAreaLabel.value = city
  clearLocationSearchState()
  suggestedLocation.value = null
  pendingCoordinates.value = null
  locationStatus.value = 'idle'
  locationMessage.value =
    t('client.location.manualRadiusInfo')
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

  confirmSearchLocation(city, coordinates.latitude, coordinates.longitude)

  suggestedLocation.value = null
  pendingCoordinates.value = null
  locationStatus.value = 'idle'
  clearLocationSearchState()
}

function confirmSearchLocation(city: string, latitude: number, longitude: number) {
  confirmedLocation.value = { city, latitude, longitude }
  manualAreaLabel.value = ''
  locationQuery.value = city
  locationMessage.value = null
  void loadNearbyBarbers()
}

async function loadNearbyBarbers() {
  const location = confirmedLocation.value
  if (!location) return

  const requestId = ++barberSearchRequestId
  nearbyBarbers.value = []
  barberSearchError.value = null
  barberSearchStatus.value = 'loading'

  try {
    const response = await barberDiscoveryApi.searchNearby({
      latitude: location.latitude,
      longitude: location.longitude,
      radius_km: searchRadiusKm.value,
    })

    if (requestId !== barberSearchRequestId || confirmedLocation.value !== location) {
      return
    }

    if (!response.success) {
      barberSearchStatus.value = 'error'
      barberSearchError.value = t('client.discovery.searchServiceFailed')
      return
    }

    nearbyBarbers.value = response.data
    barberSearchStatus.value = response.data.length > 0 ? 'loaded' : 'empty'
  } catch (error) {
    if (requestId !== barberSearchRequestId) return
    console.error('[onboarding] Nearby barber search failed:', error)
    barberSearchStatus.value = 'error'
    barberSearchError.value = t('client.discovery.connectionFailed')
  }
}

function openBarberProfile(barber: NearbyBarber) {
  followErrorBarberId.value = null
  followActionError.value = null
  selectedBarber.value = barber
}

function toggleSelectedBarberFollow() {
  if (selectedBarber.value) void toggleBarberFollow(selectedBarber.value)
}

async function toggleBarberFollow(barber: NearbyBarber) {
  if (followPendingBarberId.value !== null) return

  const wasFollowing = onboardingStore.followedBarberIds.includes(barber.barber_id)
  followPendingBarberId.value = barber.barber_id
  followErrorBarberId.value = barber.barber_id
  followActionError.value = null

  try {
    const response = wasFollowing
      ? await profileApi.unfollowBarber(barber.barber_id)
      : await profileApi.followBarber(barber.barber_id)

    if (!response.success) {
      followActionError.value = t('client.discovery.followUpdateFailed')
      return
    }

    const nextIds = wasFollowing
      ? onboardingStore.followedBarberIds.filter(id => id !== barber.barber_id)
      : [...onboardingStore.followedBarberIds, barber.barber_id]
    clientProfileStore.setFollowedBarberIds(nextIds)
    followErrorBarberId.value = null
    followActionError.value = null

    const followerDelta = wasFollowing ? -1 : 1
    const updatedBarber: NearbyBarber = {
      ...barber,
      follower_count: Math.max(0, barber.follower_count + followerDelta),
    }
    nearbyBarbers.value = nearbyBarbers.value.map(item =>
      item.barber_id === barber.barber_id ? updatedBarber : item,
    )
    if (selectedBarber.value?.barber_id === barber.barber_id) {
      selectedBarber.value = updatedBarber
    }
  } catch (error) {
    console.error('[onboarding] Follow action failed:', error)
    followErrorBarberId.value = barber.barber_id
    followActionError.value = t('client.discovery.followUpdateFailed')
  } finally {
    followPendingBarberId.value = null
  }
}

function closeBarberProfile() {
  selectedBarber.value = null
}
</script>
