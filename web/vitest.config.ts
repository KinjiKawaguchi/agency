import react from '@vitejs/plugin-react'
import { defineConfig } from 'vitest/config'

// Kept apart from vite.config.ts so tests do not load the dev-server mock node plugin.
export default defineConfig({
  plugins: [react()],
  // The icons are one file shared with the iPhone and Android apps (design/icons), outside this folder.
  server: { fs: { allow: ['.', '../design/icons'] } },
  test: {
    environment: 'jsdom',
    globals: true,
    setupFiles: ['./src/test/setup.ts'],
    css: false,
    // mutation/ is the tooling that reads the lines a pull request changes (scripts/mutate-diff.ts); it is not the app.
    include: ['src/**/*.test.{ts,tsx}', 'mutation/**/*.test.ts'],
    // Several agents share this machine and its load can be far above its cores; a test that is only slow
    // should not fail. A test that is wrong still fails, only later.
    testTimeout: 20_000,
    // On CI a failing test is run twice more, and one that then passes is written down (see
    // src/test/flakyReporter.ts) and shown in the summary of the run, so a flake does not stop a merge
    // but does not go unseen either.
    retry: process.env.CI ? 2 : 0,
    reporters: process.env.CI ? ['default', './src/test/flakyReporter.ts'] : ['default'],
  },
})
