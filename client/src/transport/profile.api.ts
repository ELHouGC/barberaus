import { api } from './http'
import type { ApiResponse } from './envelopes'
import type {
  AvatarSignatureResponse,
  ClientProfileResponse,
  StylePreferencesResponse,
  UpdateAvatarRequest,
} from './profile.contracts'

export const profileApi = {
  async getProfile(): Promise<ApiResponse<ClientProfileResponse>> {
    return api.get<ClientProfileResponse>('/me/profile')
  },

  async getSignature(): Promise<ApiResponse<AvatarSignatureResponse>> {
    return api.get<AvatarSignatureResponse>('/client/avatar/signature')
  },

  async saveAvatar(payload: UpdateAvatarRequest): Promise<ApiResponse<void>> {
    return api.post<void>('/client/avatar', payload)
  },

  async removeAvatar(): Promise<ApiResponse<void>> {
    return api.delete<void>('/client/avatar')
  },

  async saveStylePreferences(
    selectedStylePhotoIds: string[],
  ): Promise<ApiResponse<StylePreferencesResponse>> {
    return api.put<StylePreferencesResponse>('/me/style-preferences', {
      selected_style_photo_ids: selectedStylePhotoIds,
    })
  },

  async followBarber(barberId: string): Promise<ApiResponse<void>> {
    return api.post<void>('/me/barbers/' + encodeURIComponent(barberId) + '/follow')
  },

  async unfollowBarber(barberId: string): Promise<ApiResponse<void>> {
    return api.delete<void>('/me/barbers/' + encodeURIComponent(barberId) + '/follow')
  },
}
