import { defineConfig, devices } from '@playwright/test'

// The names a request's page looks up, counted from the browser's own log (`e2e-names/`). The browser must be a whole Chromium: the headless shell
// has no part that looks names up ahead of time, so a run in it counts 0 for a page that the browser in use would let look names up. The tests start
// their browsers themselves, so the project's `launchOptions` are not used; the built client runs against the mock node served by `vite preview`, as in
// `playwright.config.ts`. AGENCY_CHROMIUM_PATH points at a whole Chromium on a machine that has one; without it Playwright's own is used.
// AGENCY_E2E_PORT gives a run its own preview server.
const ownPort = process.env.AGENCY_E2E_PORT
const port = ownPort === undefined ? 4173 : Number(ownPort)

export default defineConfig({
  testDir: 'e2e-names',
  outputDir: 'e2e-names-results',
  fullyParallel: false,
  workers: 1,
  retries: 0,
  timeout: 240_000,
  reporter: process.env.CI ? [['github'], ['list']] : 'list',
  use: { baseURL: `http://127.0.0.1:${port}`, trace: 'retain-on-failure' },
  webServer: {
    command: `npx vite preview --host 127.0.0.1 --port ${port} --strictPort${ownPort === undefined ? '' : ' --bypass-lock'}`,
    url: `http://127.0.0.1:${port}`,
    reuseExistingServer: !process.env.CI && ownPort === undefined,
  },
  projects: [{ name: 'chromium', use: { ...devices['Desktop Chrome'] } }],
})
