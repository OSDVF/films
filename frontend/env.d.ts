/// <reference types="vite/client" />
/// <reference types="vue-router/client" />

interface ImportMetaEnv {
  /**
   * Base URL of the backend REST API, e.g. `http://localhost:8083`.
   * Required: the build fails when it is missing (see vite.config.ts).
   */
  readonly VITE_API_URL: string
}
