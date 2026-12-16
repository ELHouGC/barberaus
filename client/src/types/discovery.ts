import type { SearchRadiusKm } from '@/stores/onboarding.store'

export type FilterSheet = 'distance' | 'services' | 'all' | null
export type FilterSheetName = Exclude<FilterSheet, null>
export type { SearchRadiusKm }

export type LocationStatus =
  | 'idle'
  | 'requesting'
  | 'success'
  | 'denied'
  | 'disabled'
  | 'unavailable'
  | 'unresolved'
