import { fileURLToPath } from 'node:url'
import { mergeConfig, defineConfig, configDefaults } from 'vitest/config'
import viteConfig from './vite.config.ts'

// vite.config.ts uses the callback form (to load .env per mode); resolve it
// for the test environment before merging.
const baseConfig =
  typeof viteConfig === 'function'
    ? viteConfig({ command: 'serve', mode: 'test', isSsrBuild: false, isPreview: false })
    : viteConfig

export default mergeConfig(
  baseConfig,
  defineConfig({
    // Unit tests stay hermetic: do not load the repository-root .env.
    envDir: fileURLToPath(new URL('./', import.meta.url)),
    test: {
      environment: 'jsdom',
      exclude: [...configDefaults.exclude, 'e2e/**'],
      root: fileURLToPath(new URL('./', import.meta.url)),
    },
  }),
)
