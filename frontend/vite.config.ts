import { fileURLToPath, URL } from 'node:url'

import { defineConfig, loadEnv } from 'vite'
import vue from '@vitejs/plugin-vue'
import vueRouter from 'vue-router/vite'
import vueDevTools from 'vite-plugin-vue-devtools'
import csp from 'vite-plugin-csp-guard'
import { data, definePolicy, self, unsafeInline } from 'csp-toolkit'
import Icons from 'unplugin-icons/vite'
import IconsResolver from 'unplugin-icons/resolver'
import Components from 'unplugin-vue-components/vite'

/** `VITE_*` variables the app cannot work without. */
const REQUIRED_ENV = ['VITE_API_URL'] as const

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
        algorithm: 'sha256',
        dev: {
          outlierSupport: ['vue'],
        },
        policy: definePolicy({
          scriptSrc: [self],
          styleSrcElem: [self, unsafeInline],
          styleSrcAttr: [self, unsafeInline],
          defaultSrc: [self, env.VITE_API_URL],
          imgSrc: [self, data],
        }),
        build: {
          // SRI is currently disabled: vite-plugin-csp-guard 4.0.1 rewrites
          // Vite 8's `__VITE_PRELOAD__<hash>` markers with a regex that only
          // matches the prefix, leaving `<hash>` behind and producing invalid
          // JS (`[]2306d…`). The CSP itself is still generated.
          sri: false,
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
