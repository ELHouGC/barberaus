import { defineStore } from 'pinia'
import { ref } from 'vue'

import { profileApi } from '@/transport/profile.api'
import type { ClientProfileResponse } from '@/transport/profile.contracts'
import { useAuthStore } from '@/stores/auth'
import { useOnboardingStore } from '@/stores/onboarding.store'

export type ClientProfileLoadStatus =
  | 'idle'
  | 'loading'
  | 'ready'
  | 'not-initialized'
  | 'error'

export const useClientProfileStore = defineStore('client-profile', () => {
  const profile = ref<ClientProfileResponse | null>(null)
  const status = ref<ClientProfileLoadStatus>('idle')
  const errorCode = ref<string | null>(null)
  const loadedForUserId = ref<string | null>(null)
  const activeUserId = ref<string | null>(null)

  let inFlight: Promise<void> | null = null
  let inFlightUserId: string | null = null

  function setFollowedBarberIds(ids: string[]): void {
    const normalizedIds = [...new Set(ids)]
    if (profile.value) {
      profile.value = { ...profile.value, followed_barber_ids: normalizedIds }
    }
    useOnboardingStore().setFollowedBarberIds(normalizedIds)
  }

  async function restoreForCurrentSession(force = false): Promise<void> {
    const authStore = useAuthStore()
    const userId = authStore.user?.user_id

    if (!authStore.isAuthenticated || !userId) return

    // Never carry one account's saved profile or local onboarding state into
    // another account in the same app process.
    if (activeUserId.value !== userId) {
      if (activeUserId.value !== null) {
        useOnboardingStore().resetDraft()
      }
      profile.value = null
      loadedForUserId.value = null
      status.value = 'idle'
      errorCode.value = null
      activeUserId.value = userId
    }

    if (
      !force &&
      loadedForUserId.value === userId &&
      (status.value === 'ready' || status.value === 'not-initialized')
    ) {
      return
    }

    if (inFlight && inFlightUserId === userId) {
      return inFlight
    }

    const request = (async () => {
      status.value = 'loading'
      errorCode.value = null

      try {
        const response = await profileApi.getProfile()

        // Ignore a response that completed after the active account changed.
        if (!authStore.isAuthenticated || authStore.user?.user_id !== userId) {
          return
        }

        if (response.success) {
          profile.value = response.data
          useOnboardingStore().restorePersistedProfile(response.data)
          status.value = 'ready'
          loadedForUserId.value = userId
          return
        }

        // The user-view row itself can be absent when the original projection
        // failed. For an authenticated account this is also recoverable from
        // the verification outbox, so keep the user on the pending-setup path.
        if (
          response.error.code === 'CLIENT_PROFILE_NOT_INITIALIZED' ||
          response.error.code === 'USER_NOT_FOUND'
        ) {
          profile.value = null
          status.value = 'not-initialized'
          loadedForUserId.value = userId
          errorCode.value = response.error.code
          return
        }

        profile.value = null
        status.value = 'error'
        errorCode.value = response.error.code
      } catch {
        if (authStore.isAuthenticated && authStore.user?.user_id === userId) {
          profile.value = null
          status.value = 'error'
          errorCode.value = 'PROFILE_RESTORE_FAILED'
        }
      }
    })()

    inFlight = request
    inFlightUserId = userId

    try {
      await request
    } finally {
      if (inFlight === request) {
        inFlight = null
        inFlightUserId = null
      }
    }
  }

  return {
    profile,
    status,
    errorCode,
    loadedForUserId,
    restoreForCurrentSession,
    setFollowedBarberIds,
  }
})
