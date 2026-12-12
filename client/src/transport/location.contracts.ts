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
