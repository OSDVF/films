// @vitest-environment node
import { describe, expect, it } from 'vitest'

import { LoginResponse } from '@/gen/login'

/**
 * Opt-in integration test of the real JWT flow against a live backend:
 *
 *   bun run infra
 *   bun run dev
 *   bun run test:smoke
 *
 * Needs `VITE_API_URL` plus credentials (`API_USER`/`API_PASSWORD`, falling
 * back to `DEFAULT_ADMIN_LOGIN`/`DEFAULT_ADMIN_PASSWORD`). Skipped otherwise.
 */
const apiUrl = process.env.VITE_API_URL
const apiUser = process.env.API_USER ?? process.env.DEFAULT_ADMIN_LOGIN
const apiPassword = process.env.API_PASSWORD ?? process.env.DEFAULT_ADMIN_PASSWORD
const liveBackend = apiUrl !== undefined && apiUser !== undefined && apiPassword !== undefined

describe.runIf(liveBackend)('JWT authentication against the live backend', () => {
  it('issues a cookie and a bearer token that both authenticate', async () => {
    const base = apiUrl!
    const anonymous = await fetch(`${base}/record`, {
      headers: { 'x-requested-with': 'XMLHttpRequest' },
    })
    expect(anonymous.status).toBe(401)

    const loginResponse = await fetch(`${base}/auth/login`, {
      method: 'POST',
      headers: { 'content-type': 'application/json' },
      body: JSON.stringify({ login: apiUser, password: apiPassword }),
    })
    expect(loginResponse.status).toBe(200)

    const setCookie = loginResponse.headers.get('set-cookie') ?? ''
    expect(setCookie).toContain('films_session=')
    expect(setCookie).toContain('HttpOnly')
    expect(setCookie).toContain('SameSite=Strict')
    const cookie = setCookie.split(';')[0]!

    const session = LoginResponse.decode(new Uint8Array(await loginResponse.arrayBuffer()))
    expect(session.token.length).toBeGreaterThan(0)

    // The session cookie authenticates.
    const byCookie = await fetch(`${base}/record`, { headers: { cookie } })
    expect(byCookie.status).toBe(200)

    // The bearer token authenticates.
    const byBearer = await fetch(`${base}/record`, {
      headers: { authorization: `Bearer ${session.token}` },
    })
    expect(byBearer.status).toBe(200)

    // A tampered token does not.
    const tampered = await fetch(`${base}/record`, {
      headers: { authorization: `Bearer ${session.token}x` },
    })
    expect(tampered.status).toBe(401)

    // Logout expires the cookie.
    const logout = await fetch(`${base}/auth/logout`, { method: 'POST', headers: { cookie } })
    expect(logout.status).toBe(204)
    expect(logout.headers.get('set-cookie') ?? '').toContain('Max-Age=0')
  })
})
