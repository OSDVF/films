import { defineStore } from 'pinia'
import { ref } from 'vue'

import { ApiError } from '@/api/client'
import { login as loginRequest, logout as logoutRequest } from '@/api/auth'

/**
 * Session state. The session itself lives in an HttpOnly cookie, so
 * `authenticated` is only what this tab knows: `null` until the first request
 * tells us, then set by a login, a logout, or a `401` from the API.
 */
export const useAuthStore = defineStore('auth', () => {
  const authenticated = ref<boolean | null>(null)
  const loading = ref(false)
  const error = ref<string | null>(null)

  /** Log in; returns whether the credentials were accepted. */
  async function login(name: string, password: string): Promise<boolean> {
    loading.value = true
    error.value = null
    try {
      await loginRequest(name, password)
      authenticated.value = true
      return true
    } catch (err) {
      authenticated.value = false
      error.value =
        err instanceof ApiError || err instanceof Error ? err.message : 'unexpected error'
      return false
    } finally {
      loading.value = false
    }
  }

  /** Clear the session cookie (best effort) and the local state. */
  async function logout(): Promise<void> {
    try {
      await logoutRequest()
    } catch {
      // The cookie may already be gone; local state is cleared regardless.
    }
    authenticated.value = false
  }

  /** Called by the API client when any request comes back `401`. */
  function markUnauthenticated(): void {
    authenticated.value = false
  }

  function clearError(): void {
    error.value = null
  }

  return { authenticated, loading, error, login, logout, markUnauthenticated, clearError }
})
