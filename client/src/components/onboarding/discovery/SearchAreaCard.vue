<template>
  <section ref="rootElement" class="location-card" :aria-label="t('client.location.selectionAria')">
    <div v-if="isEditing" class="search-view">
      <label class="location-label" for="search-area-input">{{ t('client.location.searchArea') }}</label>

      <div class="input-wrap" :dir="locale === 'ar' ? 'rtl' : 'ltr'">
        <svg
          class="search-icon"
          viewBox="0 0 24 24"
          fill="none"
          stroke="currentColor"
          stroke-width="1.8"
          aria-hidden="true"
        >
          <circle cx="11" cy="11" r="7" />
          <path d="m20 20-4-4" />
        </svg>

        <input
          id="search-area-input"
          ref="inputElement"
          :value="query"
          type="search"
          dir="auto"
          maxlength="100"
          autocomplete="off"
          :placeholder="t('client.location.placeholder')"
          role="combobox"
          aria-autocomplete="list"
          aria-controls="location-suggestions"
          :aria-expanded="showDropdown"
          :aria-activedescendant="activeSuggestionId"
          @input="handleQueryInput"
          @focus="handleInputFocus"
          @keydown="handleInputKeydown"
        />

        <button
          v-if="query.trim()"
          class="clear"
          type="button"
          :aria-label="t('client.location.clearAria')"
          @click="clearQuery"
        >
          {{ t('client.location.clear') }}
        </button>

        <div
          v-if="showDropdown"
          id="location-suggestions"
          class="dropdown"
          role="listbox"
          :aria-label="t('client.location.suggestionsAria')"
        >
          <div v-if="locationSearchStatus === 'searching'" class="dropdown-message loading-row" role="status">
            <span class="spinner" aria-hidden="true"></span>
            <span>{{ t('client.location.findingMatches') }}</span>
          </div>

          <template v-else-if="locationSearchStatus === 'results'">
            <div
              v-if="!locationSearchSuggestions.length"
              class="dropdown-message"
            >
              {{ t('client.location.noVerifiedPlaces') }}
            </div>

            <button
              v-for="(suggestion, index) in visibleSuggestions"
              :id="`location-suggestion-${index}`"
              :key="`${suggestion.latitude}:${suggestion.longitude}`"
              type="button"
              class="suggestion"
              dir="auto"
              :class="{ focused: focusedSuggestionIndex === index }"
              role="option"
              :aria-selected="focusedSuggestionIndex === index"
              @pointerdown.prevent
              @click="chooseSuggestion(suggestion)"
            >
              <strong>{{ suggestionTitle(suggestion) }}</strong>
              <small>{{ suggestion.display_name }}</small>
            </button>

            <button
              v-if="query.trim()"
              type="button"
              class="suggestion manual-row"
              dir="auto"
              role="option"
              aria-selected="false"
              @pointerdown.prevent
              @click="chooseManualEntry"
            >
              <strong>{{ t('client.location.useQuery', { query: query.trim() }) }}</strong>
              <small>{{ t('client.location.manualUnverified') }}</small>
            </button>
          </template>

          <template v-else-if="locationSearchStatus === 'unavailable'">
            <div class="dropdown-message">
              {{ t('client.location.suggestionsFailed') }}
            </div>
            <button
              v-if="query.trim()"
              type="button"
              class="suggestion manual-row"
              role="option"
              aria-selected="false"
              @pointerdown.prevent
              @click="chooseManualEntry"
            >
              <strong>{{ t('client.location.useQuery', { query: query.trim() }) }}</strong>
              <small>{{ t('client.location.manualUnverified') }}</small>
            </button>
          </template>
        </div>
      </div>

      <p class="helper" :class="helperTone">
        {{ helperMessage }}
      </p>

      <div class="location-actions">
        <button
          type="button"
          class="location-action"
          :disabled="locationStatus === 'requesting'"
          @click="emit('detect-location')"
        >
          <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" aria-hidden="true">
            <path d="M12 2v3m0 14v3M2 12h3m14 0h3" />
            <circle cx="12" cy="12" r="5" />
          </svg>
          <span>{{ locationStatus === 'requesting' ? t('client.location.detecting') : t('client.location.currentLocation') }}</span>
        </button>

        <button
          v-if="query.trim() && !suggestedLocation"
          type="button"
          class="location-action confirm"
          @click="confirmManualLocation"
        >
          {{ selectedLocationSuggestion ? t('client.location.confirmSelected') : t('client.location.confirmArea') }}
        </button>
      </div>

      <div
        v-if="suggestedLocation"
        class="gps-suggestion"
        aria-live="polite"
      >
        <span class="gps-suggestion-label">{{ t('client.location.suggestedArea') }}</span>
        <strong dir="auto">{{ reverseLocationTitle }}</strong>
        <span class="gps-suggestion-detail" dir="auto">{{ suggestedLocation.display_name }}</span>
        <button type="button" class="location-action confirm" @click="confirmGpsLocation">
          {{ t('client.location.useThisArea') }}
        </button>
      </div>

      <div
        v-if="locationStatus === 'requesting'"
        class="gps-status"
        role="status"
      >
        <span class="spinner" aria-hidden="true"></span>
        <span>{{ t('client.location.detectingApprox') }}</span>
      </div>

      <div
        v-else-if="locationStatus === 'denied'"
        class="gps-status warning"
        role="alert"
      >
        <span>
          {{ t('client.location.denied') }}
          <button type="button" class="inline-link" @click="focusSearch">{{ t('client.location.searchManually') }}</button>
        </span>
      </div>

      <div
        v-else-if="locationStatus === 'unavailable'"
        class="gps-status warning"
        role="alert"
      >
        <span>
          {{ t('client.location.unavailable') }}
          <button type="button" class="inline-link" @click="focusSearch">{{ t('client.location.searchManually') }}</button>
        </span>
      </div>

      <div
        v-else-if="locationStatus === 'unresolved'"
        class="gps-status warning"
        role="alert"
      >
        <span>
          {{ t('client.location.unresolved') }}
          <button type="button" class="inline-link" @click="focusSearch">{{ t('client.location.searchManually') }}</button>
        </span>
      </div>

      <p v-if="showAttribution" class="attribution">
        ©
        <a href="https://www.openstreetmap.org/copyright" target="_blank" rel="noopener noreferrer">
          OpenStreetMap contributors
        </a>
      </p>
    </div>

    <div v-else class="selected-view">
      <span class="location-label">{{ t('client.location.searchArea') }}</span>
      <div class="selected-row">
        <span class="pin" aria-hidden="true">
          <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8">
            <path d="M20 10c0 5-8 11-8 11S4 15 4 10a8 8 0 1 1 16 0Z" />
            <circle cx="12" cy="10" r="2.5" />
          </svg>
        </span>

        <span class="selected-copy">
          <strong dir="auto">{{ city }}</strong>
          <span>
            {{ hasVerifiedCoordinates
              ? t('client.location.selectedVerified')
              : t('client.location.selectedManual') }}
          </span>
        </span>

        <button type="button" class="change" @click="changeArea">{{ t('client.location.change') }}</button>
      </div>
    </div>
  </section>
</template>

<script setup lang="ts">
import { computed, nextTick, onBeforeUnmount, onMounted, ref, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import type {
  LocationSearchStatus,
  LocationSearchSuggestion,
  ReverseLocationResponse,
} from '@/transport/location.contracts'
import type { LocationStatus } from '@/types/discovery'

const { t, locale } = useI18n()

const props = defineProps<{
  city: string
  query: string
  hasVerifiedCoordinates: boolean
  locationStatus: LocationStatus
  suggestedLocation: ReverseLocationResponse | null
  locationSearchSuggestions: LocationSearchSuggestion[]
  locationSearchStatus: LocationSearchStatus
  selectedLocationSuggestion: LocationSearchSuggestion | null
}>()

const emit = defineEmits<{
  (event: 'update:query', value: string): void
  (event: 'change-area'): void
  (event: 'detect-location'): void
  (event: 'use-suggested-location'): void
  (event: 'select-location-suggestion', suggestion: LocationSearchSuggestion): void
  (event: 'use-manual-entry'): void
  (event: 'confirm-location'): void
}>()

const rootElement = ref<HTMLElement | null>(null)
const inputElement = ref<HTMLInputElement | null>(null)
const isEditing = ref(!props.city.trim())
const dropdownOpen = ref(false)
const focusedSuggestionIndex = ref(-1)

const visibleSuggestions = computed(() => props.locationSearchSuggestions.slice(0, 5))

const showDropdown = computed(() => (
  isEditing.value &&
  dropdownOpen.value &&
  props.query.trim().length >= 3 &&
  !props.selectedLocationSuggestion &&
  props.locationSearchStatus !== 'idle'
))

const activeSuggestionId = computed(() => (
  focusedSuggestionIndex.value >= 0
    ? `location-suggestion-${focusedSuggestionIndex.value}`
    : undefined
))

const helperMessage = computed(() => {
  if (props.selectedLocationSuggestion) {
    return t('client.location.helperSelected')
  }

  if (props.locationSearchStatus === 'unavailable') {
    return t('client.location.helperUnavailable')
  }

  if (props.query.trim().length > 0 && props.query.trim().length < 3) {
    return t('client.location.helperMinChars')
  }

  if (props.query.trim()) {
    return t('client.location.helperMatchOrManual')
  }

  return t('client.location.helperChoose')
})

const helperTone = computed(() => {
  if (props.selectedLocationSuggestion) return 'success'
  if (props.locationSearchStatus === 'unavailable') return 'warning'
  return ''
})

const reverseLocationTitle = computed(() => {
  const location = props.suggestedLocation
  if (!location) return ''

  return (
    location.locality ||
    location.district ||
    location.region ||
    location.country ||
    location.display_name
  )
})

const showAttribution = computed(() => (
  Boolean(props.suggestedLocation) ||
  Boolean(props.selectedLocationSuggestion) ||
  (props.locationSearchStatus === 'results' && props.locationSearchSuggestions.length > 0)
))

watch(
  () => props.city,
  (city) => {
    if (city.trim()) {
      isEditing.value = false
    } else {
      isEditing.value = true
    }
  },
  { immediate: true },
)

watch(
  () => props.locationSearchStatus,
  (status) => {
    if (
      status !== 'idle' &&
      props.query.trim().length >= 3 &&
      !props.selectedLocationSuggestion
    ) {
      dropdownOpen.value = true
      focusedSuggestionIndex.value = props.locationSearchSuggestions.length ? 0 : -1
    } else if (status === 'idle') {
      dropdownOpen.value = false
    }
  },
)

watch(
  () => props.selectedLocationSuggestion,
  (suggestion) => {
    if (suggestion) {
      dropdownOpen.value = false
      focusedSuggestionIndex.value = -1
    }
  },
)

function handleQueryInput(event: Event) {
  const value = (event.target as HTMLInputElement).value
  emit('update:query', value)
  dropdownOpen.value = value.trim().length >= 3
  focusedSuggestionIndex.value = -1
}

function handleInputFocus() {
  if (
    props.query.trim().length >= 3 &&
    props.locationSearchStatus !== 'idle' &&
    !props.selectedLocationSuggestion
  ) {
    dropdownOpen.value = true
  }
}

function handleInputKeydown(event: KeyboardEvent) {
  if (event.key === 'Escape') {
    dropdownOpen.value = false
    focusedSuggestionIndex.value = -1
    return
  }

  if (event.key === 'ArrowDown' && showDropdown.value && visibleSuggestions.value.length) {
    event.preventDefault()
    focusedSuggestionIndex.value = (
      focusedSuggestionIndex.value + 1
    ) % visibleSuggestions.value.length
    return
  }

  if (event.key === 'ArrowUp' && showDropdown.value && visibleSuggestions.value.length) {
    event.preventDefault()
    focusedSuggestionIndex.value = focusedSuggestionIndex.value <= 0
      ? visibleSuggestions.value.length - 1
      : focusedSuggestionIndex.value - 1
    return
  }

  if (event.key === 'Enter') {
    event.preventDefault()

    const focused = visibleSuggestions.value[focusedSuggestionIndex.value]
    if (showDropdown.value && focused) {
      chooseSuggestion(focused)
    } else if (props.query.trim()) {
      confirmManualLocation()
    }
  }
}

function suggestionTitle(suggestion: LocationSearchSuggestion) {
  return (
    suggestion.name ||
    suggestion.locality ||
    suggestion.display_name.split(',')[0]?.trim() ||
    suggestion.display_name
  )
}

function chooseSuggestion(suggestion: LocationSearchSuggestion) {
  dropdownOpen.value = false
  focusedSuggestionIndex.value = -1
  emit('select-location-suggestion', suggestion)
}

function chooseManualEntry() {
  dropdownOpen.value = false
  focusedSuggestionIndex.value = -1
  emit('use-manual-entry')
}

function clearQuery() {
  emit('update:query', '')
  dropdownOpen.value = false
  focusedSuggestionIndex.value = -1
  void nextTick(() => inputElement.value?.focus())
}

function confirmManualLocation() {
  if (!props.query.trim()) return

  dropdownOpen.value = false
  isEditing.value = false
  emit('confirm-location')
}

function confirmGpsLocation() {
  dropdownOpen.value = false
  isEditing.value = false
  emit('use-suggested-location')
}

function changeArea() {
  isEditing.value = true
  dropdownOpen.value = false
  focusedSuggestionIndex.value = -1
  emit('change-area')
  void nextTick(() => inputElement.value?.focus())
}

function focusSearch() {
  isEditing.value = true
  void nextTick(() => inputElement.value?.focus())
}

function handleOutsidePointer(event: PointerEvent) {
  if (event.target instanceof Node && !rootElement.value?.contains(event.target)) {
    dropdownOpen.value = false
  }
}

onMounted(() => {
  document.addEventListener('pointerdown', handleOutsidePointer)
})

onBeforeUnmount(() => {
  document.removeEventListener('pointerdown', handleOutsidePointer)
})
</script>

<style scoped>
.location-card {
  position: relative;
  z-index: 20;
  margin-top: 24px;
  padding: 14px;
  border: 1px solid #27272a;
  border-radius: 16px;
  background: #18181b;
}

.location-label {
  display: block;
  margin-bottom: 8px;
  color: #71717a;
  font-size: 10px;
  font-weight: 800;
  letter-spacing: 0.14em;
  text-transform: uppercase;
}

.input-wrap {
  position: relative;
}

.search-icon {
  position: absolute;
  top: 50%;
  inset-inline-start: 14px;
  width: 17px;
  height: 17px;
  transform: translateY(-50%);
  color: #71717a;
  pointer-events: none;
}

input {
  font: inherit;
}

.location-card input {
  width: 100%;
  height: 46px;
  padding: 0;
  border: 1px solid #3f3f46;
  border-radius: 12px;
  outline: none;
  background: #09090b;
  color: #fafafa;
  font-size: 13px;
  font-weight: 600;
  text-align: start;
  transition: border-color 160ms ease, box-shadow 160ms ease;
}

.location-card input::placeholder {
  color: #71717a;
  font-weight: 500;
}

.input-wrap:dir(ltr) input {
  padding-left: 42px;
  padding-right: 68px;
}

.input-wrap:dir(rtl) input {
  padding-right: 42px;
  padding-left: 68px;
}

.location-card input::-webkit-search-cancel-button {
  display: none;
}

.location-card input:focus {
  border-color: #f59e0b;
  box-shadow: 0 0 0 3px rgb(245 158 11 / 10%);
}

.clear {
  position: absolute;
  top: 50%;
  inset-inline-end: 10px;
  min-height: 28px;
  padding: 0 7px;
  border: 0;
  border-radius: 7px;
  transform: translateY(-50%);
  background: transparent;
  color: #a1a1aa;
  font-size: 11px;
  font-weight: 700;
}

.clear:hover {
  background: #27272a;
  color: #fafafa;
}

.dropdown {
  position: absolute;
  z-index: 40;
  top: calc(100% + 6px);
  inset-inline-start: 0;
  width: 100%;
  max-height: 260px;
  overflow-y: auto;
  border: 1px solid #3f3f46;
  border-radius: 12px;
  background: #18181b;
  box-shadow: 0 16px 36px rgb(0 0 0 / 46%);
}

.suggestion {
  display: block;
  width: 100%;
  min-height: 42px;
  padding: 9px 13px;
  border: 0;
  border-bottom: 1px solid rgb(63 63 70 / 65%);
  background: transparent;
  color: #e4e4e7;
  text-align: start;
  font-size: 12px;
  line-height: 1.25;
}

.suggestion:last-child {
  border-bottom: 0;
}

.suggestion:hover,
.suggestion.focused {
  background: #27272a;
  color: #fafafa;
}

.suggestion:focus-visible {
  outline: 2px solid #f59e0b;
  outline-offset: -2px;
}

.suggestion strong,
.suggestion small {
  display: block;
}

.suggestion strong {
  font-weight: 700;
}

.suggestion small {
  margin-top: 2px;
  color: #71717a;
  font-size: 10px;
}

.dropdown-message {
  min-height: 42px;
  padding: 11px 13px;
  color: #a1a1aa;
  font-size: 11px;
  line-height: 1.45;
}

.loading-row {
  display: flex;
  align-items: center;
  gap: 9px;
}

.spinner {
  width: 14px;
  height: 14px;
  flex: 0 0 auto;
  border: 2px solid #3f3f46;
  border-top-color: #f59e0b;
  border-radius: 50%;
  animation: spin 700ms linear infinite;
}

@keyframes spin {
  to {
    transform: rotate(360deg);
  }
}

.manual-row {
  color: #fafafa;
}

.manual-row small {
  color: #a1a1aa;
}

.helper {
  min-height: 17px;
  margin: 8px 2px 0;
  color: #71717a;
  font-size: 10px;
  line-height: 1.45;
}

.helper.success {
  color: #34d399;
}

.helper.warning {
  color: #fbbf24;
}

.location-actions {
  display: grid;
  grid-template-columns: 1fr;
  gap: 8px;
  margin-top: 10px;
}

.location-action {
  display: flex;
  align-items: center;
  justify-content: center;
  gap: 8px;
  width: 100%;
  min-height: 40px;
  padding: 0 12px;
  border: 0;
  border-radius: 12px;
  background: #27272a;
  color: #fafafa;
  font-size: 12px;
  font-weight: 800;
  transition: background 160ms ease;
}

.location-action:hover {
  background: #3f3f46;
}

.location-action:disabled {
  cursor: not-allowed;
  opacity: 0.6;
}

.location-action svg {
  width: 16px;
  color: #f59e0b;
}

.confirm {
  background: #f59e0b;
  color: #09090b;
}

.confirm:hover {
  background: #d97706;
}








.gps-suggestion {
  display: grid;
  gap: 6px;
  margin-top: 10px;
  padding: 11px;
  border: 1px solid rgb(245 158 11 / 30%);
  border-radius: 12px;
  background: rgb(245 158 11 / 5%);
}

.gps-suggestion-label {
  color: #f59e0b;
  font-size: 10px;
  font-weight: 800;
  letter-spacing: 0.12em;
  text-transform: uppercase;
}

.gps-suggestion strong {
  color: #fafafa;
  font-size: 13px;
}

.gps-suggestion-detail {
  color: #a1a1aa;
  font-size: 10px;
  line-height: 1.5;
}

.gps-suggestion .location-action {
  margin-top: 4px;
}

.gps-status {
  display: flex;
  align-items: center;
  gap: 9px;
  margin-top: 10px;
  padding: 10px 11px;
  border-radius: 11px;
  background: #27272a;
  color: #d4d4d8;
  font-size: 10px;
  line-height: 1.4;
}

.gps-status.warning {
  border: 1px solid #78350f;
  background: #451a03;
  color: #fde68a;
}

.inline-link {
  padding: 0;
  border: 0;
  background: transparent;
  color: #f59e0b;
  font-size: inherit;
  font-weight: 800;
  text-decoration: underline;
}

.attribution {
  margin: 10px 0 0;
  color: #71717a;
  text-align: center;
  font-size: 10px;
}

.attribution a {
  text-decoration: underline;
}

.selected-view {
  display: block;
}

.selected-row {
  display: flex;
  align-items: center;
  gap: 11px;
}

.pin {
  display: grid;
  width: 40px;
  height: 40px;
  flex: 0 0 auto;
  place-items: center;
  border-radius: 12px;
  background: rgb(245 158 11 / 10%);
  color: #f59e0b;
}

.pin svg {
  width: 20px;
}

.selected-copy {
  min-width: 0;
  flex: 1;
}

.selected-copy strong {
  display: block;
  overflow: hidden;
  color: #fafafa;
  font-size: 14px;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.selected-copy span {
  display: block;
  margin-top: 2px;
  color: #a1a1aa;
  font-size: 10px;
  line-height: 1.4;
}

.change {
  min-height: 34px;
  padding: 0 11px;
  border: 1px solid #3f3f46;
  border-radius: 9px;
  background: transparent;
  color: #fafafa;
  font-size: 11px;
  font-weight: 800;
}

.change:hover {
  border-color: #f59e0b;
}
</style>
