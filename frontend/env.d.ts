/// <reference types="vite/client" />
/// <reference types="vue-router/client" />

interface ImportMetaEnv {
  /**
   * Base URL of the backend REST API, e.g. `http://localhost:8083`.
   * Required: the build fails when it is missing (see vite.config.ts).
   */
  readonly VITE_API_URL: string
  /**
   * Maximum width of the statistics month range, inclusive.
   * Optional; defaults to 12. Shared with the backend.
   */
  readonly MAX_STATISTICS_MONTHS?: string
  /**
   * Highest rating value, shared with the backend (`MAX_RATING`).
   * Optional; defaults to 5.
   */
  readonly MAX_RATING?: string
}
