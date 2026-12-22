// @vitest-environment node
import { afterAll, beforeAll, describe, expect, it } from 'vitest'

import { ApiError } from '@/api/client'
import {
  createRecord,
  deleteRecord,
  getRecord,
  listRecords,
  patchRecord,
  updateRecord,
} from '@/api/records'

/**
 * Opt-in integration test against a live Rust backend:
 *
 *   bun run infra
 *   bun run dev
 *   bun run test:smoke        # reads VITE_API_URL and the admin credentials from the root .env
 *
 * or, with explicit values:
 *
 *   VITE_API_URL=http://localhost:8083 API_USER=admin API_PASSWORD=... bunx vitest run records-api
 *
 * `API_USER`/`API_PASSWORD` fall back to `DEFAULT_ADMIN_LOGIN`/
 * `DEFAULT_ADMIN_PASSWORD`. Skipped automatically unless the URL and
 * credentials are available, so it never runs by accident.
 */
const apiUrl = process.env.VITE_API_URL
const apiUser = process.env.API_USER ?? process.env.DEFAULT_ADMIN_LOGIN
const apiPassword = process.env.API_PASSWORD ?? process.env.DEFAULT_ADMIN_PASSWORD
const liveBackend = apiUrl !== undefined && apiUser !== undefined && apiPassword !== undefined

describe.runIf(liveBackend)('records API against the live backend', () => {
  // The API requires authentication; the client sends no credentials, so
  // inject Basic auth into every request for the duration of this test.
  const originalFetch = globalThis.fetch

  beforeAll(() => {
    const authorization = `Basic ${Buffer.from(`${apiUser}:${apiPassword}`).toString('base64')}`
    globalThis.fetch = ((input, init = {}) =>
      originalFetch(input, {
        ...init,
        headers: {
          ...(init.headers as Record<string, string> | undefined),
          Authorization: authorization,
        },
      })) as typeof fetch
  })

  afterAll(() => {
    globalThis.fetch = originalFetch
  })

  it('runs the full CRUD cycle', async () => {
    const created = await createRecord({
      name: 'Smoke Test Film',
      date: new Date('2025-01-01T10:00:00Z'),
      rating: 4,
      description: 'A smoke test description',
    })
    expect(created.id).toBeGreaterThan(0)
    expect(created.name).toBe('Smoke Test Film')
    expect(created.date?.toISOString()).toBe('2025-01-01T10:00:00.000Z')
    expect(created.rating).toBe(4)
    expect(created.description).toBe('A smoke test description')

    const list = await listRecords()
    const listed = list.records.find((record) => record.id === created.id)
    expect(listed).toBeDefined()
    // The list endpoint returns RecordMinified: no description on the wire.
    expect('description' in listed!).toBe(false)
    expect(list.page).toBe(1)
    expect(list.pageSize).toBe(20)
    expect(list.total).toBeGreaterThanOrEqual(1)

    const secondPage = await listRecords({ page: 2, pageSize: 5 })
    expect(secondPage.page).toBe(2)
    expect(secondPage.pageSize).toBe(5)

    const patched = await patchRecord(created.id, {
      rating: 2,
      description: 'patched',
      version: created.version,
    })
    expect(patched.rating).toBe(2)
    expect(patched.name).toBe('Smoke Test Film')
    expect(patched.description).toBe('patched')

    const updated = await updateRecord(created.id, {
      name: 'Smoke Test Film II',
      date: new Date('2025-02-02T20:30:00Z'),
      rating: 5,
      description: 'replaced',
      version: patched.version,
    })
    expect(updated.name).toBe('Smoke Test Film II')
    expect(updated.date?.toISOString()).toBe('2025-02-02T20:30:00.000Z')
    expect(updated.rating).toBe(5)
    expect(updated.description).toBe('replaced')

    const fetched = await getRecord(created.id)
    expect(fetched).toEqual(updated)

    expect(await deleteRecord(created.id)).toBe(true)
    await expect(getRecord(created.id)).rejects.toMatchObject({
      name: 'ApiError',
      status: 404,
    } satisfies Partial<ApiError>)
  }, 20_000)
})
