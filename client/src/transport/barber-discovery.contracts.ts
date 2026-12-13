export interface SearchBarbersRequest {
  latitude: number
  longitude: number
  radius_km: number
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
  location_name: string | null
  location_address: string | null
  distance_km: number
}

export type BarberSearchStatus = 'idle' | 'loading' | 'loaded' | 'empty' | 'error'
