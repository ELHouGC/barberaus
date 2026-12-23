export interface SearchBarbersRequest {
  latitude: number
  longitude: number
  radius_km: number
}

export type BarberWorkArrangement =
  | {
      kind: 'shop_branch'
      shop_id: string
      shop_name: string
      branch_id: string
      branch_name: string
      location_name: string | null
      location_address: string | null
      distance_km: number
    }
  | {
      kind: 'mobile_service_area'
      area_id: string
      area_name: string
      country_code: string | null
    }

export interface NearbyBarber {
  barber_id: string
  display_name: string
  business_name: string | null
  profile_image_url: string | null
  profile_image_alt: string | null
  specialties: string[]
  follower_count: number
  rating: number | null
  available: boolean | null
  /** Nearest matching physical branch; absent for mobile-only barbers. */
  location_name: string | null
  location_address: string | null
  /** Distance to a matching physical branch; mobile-only barbers have no distance. */
  distance_km: number | null
  work_arrangements: BarberWorkArrangement[]
}

export type BarberSearchStatus = 'idle' | 'loading' | 'loaded' | 'empty' | 'error'
