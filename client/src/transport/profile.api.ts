import { api } from './http'
import type { ApiResponse } from './envelopes' 
import type {
  AvatarSignatureResponse,
  ClientProfileResponse,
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
    console.log('Saving avatar with payload:', payload)
    return api.post<void>('/client/avatar', payload)
  },

  async removeAvatar(): Promise<ApiResponse<void>> {
    return api.delete<void>('/client/avatar')
  },
}