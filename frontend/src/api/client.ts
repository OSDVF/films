/**
 * Minimal REST-over-Protobuf HTTP client shared by all API modules.
 *
 * Every payload (request and response) is a protobuf message encoded as
 * `application/x-protobuf`, generated from `proto/record.proto` into
 * `src/gen` by `bun run gen:proto`.
 */
import { ErrorResponse } from '@/gen/record'

/** Content type negotiated with the Rust backend. */
export const PROTO_CONTENT_TYPE = 'application/x-protobuf'

/** Base URL of the backend REST API (required, checked at build time). */
export const API_BASE_URL: string = import.meta.env.VITE_API_URL

/** Error carrying the HTTP status plus the backend's `ErrorResponse` message. */
export class ApiError extends Error {
  readonly status: number

  constructor(status: number, message: string) {
    super(message)
    this.name = 'ApiError'
    this.status = status
  }
}

export interface RequestOptions {
  method?: string
  /** Raw protobuf bytes to send as the request body, if any. */
  body?: Uint8Array
}

let unauthorizedHandler: (() => void) | undefined

/**
 * Register a callback invoked whenever the API answers `401`.
 * Used to send the user back to the login page.
 */
export function onUnauthorized(handler: () => void): void {
  unauthorizedHandler = handler
}

async function toApiError(response: Response, requestLabel: string): Promise<ApiError> {
  const bytes = new Uint8Array(await response.arrayBuffer())
  try {
    // Non-2xx bodies are `ErrorResponse` protobuf payloads.
    const decoded = ErrorResponse.decode(bytes)
    if (decoded.message) {
      return new ApiError(response.status, decoded.message)
    }
  } catch {
    // Fall through to the HTTP status text when the body is not decodable.
  }
  const status = response.statusText
    ? `${response.status} ${response.statusText}`
    : `HTTP ${response.status}`
  return new ApiError(response.status, `${requestLabel} failed: ${status}`)
}

/**
 * Perform a REST call and decode the protobuf response with `decode`.
 */
export async function request<T>(
  path: string,
  options: RequestOptions = {},
  decode: (bytes: Uint8Array) => T,
): Promise<T> {
  const headers: Record<string, string> = {
    Accept: PROTO_CONTENT_TYPE,
    // Marks the call as a frontend API request, which suppresses the
    // WWW-Authenticate challenge (and with it the browser's native login
    // dialog) so the SPA can redirect to /login itself.
    'X-Requested-With': 'XMLHttpRequest',
  }
  const method = options.method ?? (options.body ? 'POST' : 'GET')

  if (options.body) {
    headers['Content-Type'] = PROTO_CONTENT_TYPE
  }

  const response = await fetch(`${API_BASE_URL}${path}`, {
    method,
    headers,
    // Send the HttpOnly session cookie set by POST /auth/login.
    credentials: 'include',
    // lib.dom types `BodyInit` as `ArrayBufferView<ArrayBuffer>`; protobuf
    // writers hand back plain `Uint8Array`s which are safe to send as-is.
    body: options.body as BodyInit | undefined,
  })

  if (!response.ok) {
    if (response.status === 401) unauthorizedHandler?.()
    throw await toApiError(response, `${method} ${path}`)
  }

  const bytes = new Uint8Array(await response.arrayBuffer())
  return decode(bytes)
}
