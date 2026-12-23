import { fileURLToPath, URL } from 'node:url'

import { defineConfig, loadEnv } from 'vite'
import vue from '@vitejs/plugin-vue'
import vueRouter from 'vue-router/vite'
import vueDevTools from 'vite-plugin-vue-devtools'
import Icons from 'unplugin-icons/vite'
import IconsResolver from 'unplugin-icons/resolver'
import Components from 'unplugin-vue-components/vite'

import { csp } from './build/csp.ts'

/** `VITE_*` variables the app cannot work without. */
const REQUIRED_ENV = ['VITE_API_URL'] as const

/** CSP source expressions shared by the production and dev policies. */
// The single-quote rule cannot express a string that is just a quote, and
// Prettier keeps these double-quoted to avoid escapes.
// eslint-disable-next-line quotes
const SELF = "'self'"
// eslint-disable-next-line quotes
const UNSAFE_INLINE = "'unsafe-inline'"

export default defineConfig(({ mode }) => {
  // The repository keeps a single .env at its root, shared with the backend
  // and docker compose.
  const envDir = fileURLToPath(new URL('..', import.meta.url))
  const env = loadEnv(mode, envDir, 'VITE_') as Record<(typeof REQUIRED_ENV)[number], string> &
    Record<string, string>

  // Fail the build (and the dev server) early instead of shipping a bundle
  // that calls `undefined/record`. Unit tests do not need a live API.
  if (mode !== 'test') {
    const missing = REQUIRED_ENV.filter((name) => !env[name])
    if (missing.length > 0) {
      throw new Error(
        `Missing required environment variable(s): ${missing.join(', ')}. ` +
          'Define them in the repository root .env (see .env.example).',
      )
    }
  }

  return {
    envDir,
    // `MAX_*` tuning knobs are shared with the backend (e.g.
    // MAX_STATISTICS_MONTHS), so they are exposed to the client too.
    envPrefix: ['VITE_', 'MAX_'],
    plugins: [
      // File-based routing: generates `vue-router/auto-routes` from src/pages.
      vueRouter({ caseSensitive: false }),
      vue(),
      vueDevTools(),
      Components({
        resolvers: [IconsResolver()],
      }),
      Icons({
        compiler: 'vue3',
        autoInstall: true,
      }),
      csp({
        // Same policy the app shipped with, now generated in-repo. The
        // production policy is injected as a meta tag into the built HTML.
        production: {
          'default-src': [SELF, env.VITE_API_URL],
          'img-src': [SELF, 'data:'],
          'script-src-elem': [SELF],
          'style-src-elem': [SELF, UNSAFE_INLINE],
          'script-src': [SELF],
          'style-src-attr': [SELF, UNSAFE_INLINE],
        },
        // Dev only: Vite and the devtools inject inline scripts/styles, and
        // HMR needs a websocket. Never used for the built app.
        development: {
          'default-src': [SELF, env.VITE_API_URL],
          'img-src': [SELF, 'data:'],
          'script-src': [SELF, UNSAFE_INLINE],
          'style-src': [SELF, UNSAFE_INLINE],
          'connect-src': [SELF, env.VITE_API_URL, 'ws:'],
        },
      }),
    ],
    resolve: {
      alias: {
        '@': fileURLToPath(new URL('./src', import.meta.url)),
      },
    },
  }
})
