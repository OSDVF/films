import { fileURLToPath, URL } from 'node:url'

import { defineConfig } from 'vite'
import vue from '@vitejs/plugin-vue'
import vueDevTools from 'vite-plugin-vue-devtools'
import csp from 'vite-plugin-csp-guard'
import { definePolicy, self } from 'csp-toolkit'

export default defineConfig({
  plugins: [
    vue(),
    vueDevTools(),
    csp({
      algorithm: 'sha256',
      dev: {
        run: true,
        outlierSupport: ['vue'],
      },
      policy: definePolicy({
        scriptSrc: [self],
      }),
      build: {
        sri: true,
      },
    }),
  ],
  resolve: {
    alias: {
      '@': fileURLToPath(new URL('./src', import.meta.url)),
    },
  },
})
