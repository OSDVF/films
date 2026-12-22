import type { Page, Route } from '@playwright/test'

import { LoginResponse } from '../src/gen/login.js'
import {
  DeleteRecordResponse,
  ErrorResponse,
  ListRecordsResponse,
  Record as WatchRecord,
  RecordMinified,
} from '../src/gen/record.js'
import { StatisticsResponse, type MonthlyStatistics } from '../src/gen/statistics.js'

/** Handler for one `METHOD /path` API endpoint. */
export type ApiHandler = (route: Route, url: URL) => Promise<void> | void

/**
 * Intercept the frontend's API calls (recognized by the
 * `X-Requested-With: XMLHttpRequest` header sent by the API client) and answer
 * them with `handlers`, keyed by `METHOD /path`.
 *
 * Unmocked API calls fail loudly instead of reaching a real backend, and
 * everything else (Vite assets, ...) is left untouched.
 */
export async function mockApi(page: Page, handlers: Record<string, ApiHandler>): Promise<void> {
  await page.route('**/*', async (route) => {
    const request = route.request()
    if (request.headers()['x-requested-with']?.toLowerCase() !== 'xmlhttprequest') {
      return route.fallback()
    }

    const url = new URL(request.url())
    const handler = handlers[`${request.method()} ${url.pathname}`]
    if (!handler) {
      return route.fulfill({
        status: 500,
        body: `unmocked API call: ${request.method()} ${url.pathname}`,
      })
    }
    await handler(route, url)
  })
}

/** Answer with a protobuf-encoded message. */
export async function fulfillProto(route: Route, bytes: Uint8Array, status = 200): Promise<void> {
  await route.fulfill({
    status,
    headers: { 'content-type': 'application/x-protobuf' },
    body: Buffer.from(bytes),
  })
}

// --- protobuf fixtures (encoded with the generated codecs) --------------------

export function film(overrides: Partial<WatchRecord> = {}): WatchRecord {
  return WatchRecord.fromPartial({
    id: 1,
    name: 'Blade Runner 2049',
    date: new Date('2024-03-09T16:00:00Z'),
    rating: 5,
    description: 'A visual masterpiece.',
    version: 1,
    ...overrides,
  })
}

export function recordBytes(record: WatchRecord): Uint8Array {
  return WatchRecord.encode(record).finish()
}

export function listBytes(
  records: WatchRecord[],
  total: number,
  page = 1,
  pageSize = 20,
): Uint8Array {
  return ListRecordsResponse.encode(
    ListRecordsResponse.fromPartial({
      records: records.map((record) => RecordMinified.fromPartial(record as RecordMinified)),
      total,
      page,
      pageSize,
    }),
  ).finish()
}

export function monthly(overrides: Partial<MonthlyStatistics> = {}): MonthlyStatistics {
  return {
    month: '2026-01',
    total: 0,
    ratingHistogram: [0, 0, 0, 0, 0, 0],
    averageRating: 0,
    ...overrides,
  }
}

export function statisticsBytes(months: MonthlyStatistics[]): Uint8Array {
  const total = months.reduce((sum, month) => sum + month.total, 0)
  const average =
    total === 0
      ? 0
      : months.reduce((sum, month) => sum + month.averageRating * month.total, 0) / total

  return StatisticsResponse.encode(
    StatisticsResponse.fromPartial({ months, total, averageRating: average }),
  ).finish()
}

export function loginBytes(token = 'test-token', expiresAt = 0): Uint8Array {
  return LoginResponse.encode(LoginResponse.fromPartial({ token, expiresAt })).finish()
}

export function deleteBytes(deleted = true): Uint8Array {
  return DeleteRecordResponse.encode(DeleteRecordResponse.fromPartial({ deleted })).finish()
}

export function errorBytes(message: string): Uint8Array {
  return ErrorResponse.encode(ErrorResponse.fromPartial({ message })).finish()
}
