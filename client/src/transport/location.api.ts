import { api } from './http'
import type { ApiResponse } from './envelopes'
import type {
  LocationSearchSuggestion,
  ReverseLocationRequest,
  ReverseLocationResponse,
  SearchLocationRequest,
} from './location.contracts'

export const locationApi = {
  async reverseGeocode(
    payload: ReverseLocationRequest,
  ): Promise<ApiResponse<ReverseLocationResponse>> {
    return api.post<ReverseLocationResponse>('/me/location/reverse', payload)
  },

  async search(
    payload: SearchLocationRequest,
  ): Promise<ApiResponse<LocationSearchSuggestion[]>> {
    return api.post<LocationSearchSuggestion[]>('/me/location/search', payload)
  },
}
