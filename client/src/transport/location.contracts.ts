export interface ReverseLocationRequest {
  latitude: number
  longitude: number
}

export interface ReverseLocationResponse {
  display_name: string
  locality: string | null
  district: string | null
  region: string | null
  country: string | null
  country_code: string | null
}

export interface SearchLocationRequest {
  query: string
}

export interface LocationSearchSuggestion {
  name: string | null
  display_name: string
  latitude: number
  longitude: number
  locality: string | null
  district: string | null
  region: string | null
  country: string | null
  country_code: string | null
}

export type LocationSearchStatus = 'idle' | 'searching' | 'results' | 'unavailable'
