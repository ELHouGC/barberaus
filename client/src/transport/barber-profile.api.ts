import { api } from './http'
import type { ApiResponse } from './envelopes'
import type {
  BarberProfile,
  BarberSpecialty,
  CreateBarberProfileRequest,
} from './barber-profile.contracts'

export const barberProfileApi = {
  listSpecialties(): Promise<ApiResponse<BarberSpecialty[]>> {
    return api.get<BarberSpecialty[]>('/catalog/barber-specialties')
  },

  getMine(): Promise<ApiResponse<BarberProfile | null>> {
    return api.get<BarberProfile | null>('/me/barber-profile')
  },

  createMine(payload: CreateBarberProfileRequest): Promise<ApiResponse<BarberProfile>> {
    return api.post<BarberProfile>('/me/barber-profile', payload)
  },
}
