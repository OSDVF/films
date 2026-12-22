import { request } from '@/api/client'
import { LoginRequest, LoginResponse } from '@/gen/login'

/** POST /auth/login -- verifies credentials and sets the session cookie. */
export function login(login: string, password: string): Promise<LoginResponse> {
  const body = LoginRequest.encode(LoginRequest.fromPartial({ login, password })).finish()
  return request('/auth/login', { method: 'POST', body }, (bytes) => LoginResponse.decode(bytes))
}

/** POST /auth/logout -- clears the session cookie. */
export async function logout(): Promise<void> {
  await request('/auth/logout', { method: 'POST' }, () => undefined)
}
