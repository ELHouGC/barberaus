export interface AvatarSignatureResponse {
  signature: string
  timestamp: number
  api_key: string
  cloud_name: string
  folder: string
}

export interface CropCoordinates {
  x: number
  y: number
  width: number
  height: number
}

export interface UpdateAvatarRequest {
  asset_id: string
  avatar_url: string
  crop_coordinates: CropCoordinates
}

export interface PersistedClientAvatar {
  asset_id: string
  avatar_url: string
  crop_coordinates: CropCoordinates
}

/**
 * Fields currently returned from the persisted client-profile projection.
 * selected_styles are semantic tags, not reversible style-photo IDs.
 */
export interface ClientProfileResponse {
  is_initialized: boolean
  avatar: PersistedClientAvatar | null
  selected_styles: string[]
  followed_barber_ids: string[]
}

export interface StylePreferencesResponse {
  selected_styles: string[]
}
