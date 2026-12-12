import { api } from './http'
import type { ApiResponse } from './envelopes'
import type {
  ReverseLocationRequest,
  ReverseLocationResponse,
} from './location.contracts'

export const locationApi = {
  async reverseGeocode(
    payload: ReverseLocationRequest,
  ): Promise<ApiResponse<ReverseLocationResponse>> {
    return api.post<ReverseLocationResponse>('/me/location/reverse', payload)
  },
}
