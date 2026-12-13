import { api } from './http'
import type { ApiResponse } from './envelopes'
import type { NearbyBarber, SearchBarbersRequest } from './barber-discovery.contracts'

export const barberDiscoveryApi = {
  async searchNearby(payload: SearchBarbersRequest): Promise<ApiResponse<NearbyBarber[]>> {
    return api.post<NearbyBarber[]>('/me/barbers/search', payload)
  },
}
