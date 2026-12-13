import { computed, ref, type Ref } from 'vue'
import { useOnboardingStore } from '@/stores/onboarding.store'
import type { NearbyBarber } from '@/transport/barber-discovery.contracts'
import type { FilterSheet, FilterSheetName, SearchRadiusKm } from '@/types/discovery'

export function useBarberFilters(barbers: Readonly<Ref<NearbyBarber[]>>) {
  const onboardingStore = useOnboardingStore()

  const activeSheet = ref<FilterSheet>(null)
  const selectedServices = ref<string[]>([])

  // Draft changes are only reflected in results after the user applies them.
  const draftRadius = ref<SearchRadiusKm>(onboardingStore.searchRadiusKm)
  const draftServices = ref<string[]>([])

  // Service choices are derived from actual profiles. No static catalog or
  // unsupported service claims are introduced by the client.
  const availableServices = computed(() => {
    const services = new Set<string>()
    for (const barber of barbers.value) {
      for (const specialty of barber.specialties) {
        const value = specialty.trim()
        if (value) services.add(value)
      }
    }
    return [...services].sort((a, b) => a.localeCompare(b))
  })

  const activeFilterCount = computed(() => {
    let count = 0
    if (onboardingStore.searchRadiusKm !== 5) count++
    if (selectedServices.value.length > 0) count++
    return count
  })

  const activeSheetTitle = computed(() => {
    switch (activeSheet.value) {
      case 'distance': return 'Search distance'
      case 'services': return 'Services'
      case 'all': return 'All filters'
      default: return ''
    }
  })

  const filteredBarbers = computed(() => {
    if (selectedServices.value.length === 0) return barbers.value

    return barbers.value.filter((barber) =>
      selectedServices.value.some((service) => barber.specialties.includes(service)),
    )
  })

  function openFilter(sheet: FilterSheetName) {
    draftRadius.value = onboardingStore.searchRadiusKm
    draftServices.value = [...selectedServices.value]
    activeSheet.value = sheet
  }

  function closeFilter() {
    activeSheet.value = null
  }

  function toggleDraftService(service: string) {
    const index = draftServices.value.indexOf(service)
    if (index === -1) draftServices.value.push(service)
    else draftServices.value.splice(index, 1)
  }

  function applyFilters() {
    onboardingStore.setSearchRadius(draftRadius.value)
    selectedServices.value = [...draftServices.value]
    closeFilter()
  }

  function resetFilters() {
    onboardingStore.setSearchRadius(5)
    selectedServices.value = []
    draftRadius.value = 5
    draftServices.value = []
    closeFilter()
  }

  return {
    activeSheet,
    activeSheetTitle,
    activeFilterCount,
    activeFilters: {
      selectedServices,
    },
    draftFilters: {
      draftRadius,
      draftServices,
    },
    availableServices,
    filteredBarbers,
    openFilter,
    closeFilter,
    toggleDraftService,
    applyFilters,
    resetFilters,
  }
}
