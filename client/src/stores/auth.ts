// src/stores/auth.ts
import { ref, computed } from 'vue'
import { defineStore } from 'pinia'
import { transportApi } from '@/transport/auth.api'
import type {
  ActiveWorkspace,
  AuthResponse,
  LoginRequest,
  UserPayload,
  VerifyEmailRequest,
} from '@/transport/auth.contracts'
import type { ApiErrorResponse, ApiResponse } from '@/transport/envelopes'

export type AuthResult = { success: true } | ApiErrorResponse

export const useAuthStore = defineStore('auth', () => {
  const accessToken = ref<string | null>(null)
  const user = ref<UserPayload | null>(null)
  const isLoading = ref<boolean>(false)
  const isResendingVerification = ref<boolean>(false)

  const isAuthenticated = computed(() => !!accessToken.value)
  const hasBarberProfile = computed(() => user.value?.has_barber_profile ?? false)
  const activeWorkspace = computed<ActiveWorkspace>(
    () => user.value?.active_workspace ?? 'CLIENT',
  )

  function setSession(authData: AuthResponse) {
    accessToken.value = authData.access_token
    user.value = authData.user
  }

  function clearSession() {
    accessToken.value = null
    user.value = null
  }

  async function authenticate(request: Promise<ApiResponse<AuthResponse>>): Promise<AuthResult> {
    isLoading.value = true
    try {
      const response = await request
      if (!response.success) {
        clearSession()
        return response
      }
      setSession(response.data)
      return { success: true }
    } finally {
      isLoading.value = false
    }
  }

  const login = (credentials: LoginRequest) => authenticate(transportApi.login(credentials))
  const verifyEmail = (payload: VerifyEmailRequest) => authenticate(transportApi.verify(payload))

  async function resendVerification(userId: string): Promise<AuthResult> {
    isResendingVerification.value = true
    try {
      const response = await transportApi.resendVerification({ user_id: userId })
      return response.success ? { success: true } : response
    } finally {
      isResendingVerification.value = false
    }
  }

  async function switchWorkspace(workspace: ActiveWorkspace): Promise<AuthResult> {
    isLoading.value = true
    try {
      const response = await transportApi.switchWorkspace(workspace)
      if (!response.success) {
        if (response.error.status === 401) clearSession()
        return response
      }
      setSession(response.data)
      return { success: true }
    } finally {
      isLoading.value = false
    }
  }

  let refreshInFlight: Promise<boolean> | null = null

  function refreshSession(): Promise<boolean> {
    console.log('auth store: refreshSession()')
    refreshInFlight ??= performRefresh().finally(() => {
      refreshInFlight = null
    })
    return refreshInFlight
  }

  async function performRefresh(): Promise<boolean> {
    const response = await transportApi.refresh()
    if (response.success) {
      setSession(response.data)
      return true
    }
    if (response.error.status === 401) {
      clearSession()
    }
    return false
  }

  async function logout(): Promise<void> {
    try {
      await transportApi.logout()
    } finally {
      clearSession()
    }
  }

  return {
    accessToken,
    user,
    isLoading,
    isResendingVerification,
    isAuthenticated,
    hasBarberProfile,
    activeWorkspace,
    setSession,
    clearSession,
    verifyEmail,
    resendVerification,
    login,
    refreshSession,
    switchWorkspace,
    logout,
  }
})
