import { defineConfig, devices } from '@playwright/test'

// Runs the built client against the mock node served by `vite preview`. In CI the browser comes from
// `playwright install`. On a machine that already has a headless Chromium, AGENCY_CHROMIUM_PATH points at it.
const executablePath = process.env.AGENCY_CHROMIUM_PATH
// AGENCY_E2E_PORT gives a run its own preview server (and so its own mock node): on a machine where several people run the
// suite, the default port is shared, and a run that finds another's server uses it and its node, which the other's tests reset.
const ownPort = process.env.AGENCY_E2E_PORT
const port = ownPort === undefined ? 4173 : Number(ownPort)

export default defineConfig({
  testDir: 'e2e',
  outputDir: 'e2e-results',
  // The mock node keeps its state in memory, so tests run one at a time and reset it first.
  fullyParallel: false,
  workers: 1,
  retries: process.env.CI ? 1 : 0,
  reporter: process.env.CI ? [['github'], ['html', { open: 'never', outputFolder: process.env.E2E_REPORT_DIR ?? 'e2e-report' }], ['./e2e/flakyReporter.ts'], ['./e2e/noticeReporter.ts'], ['./e2e/fileTimesReporter.ts']] : 'list',
  use: {
    baseURL: `http://127.0.0.1:${port}`,
    trace: 'retain-on-failure',
    ...(executablePath === undefined ? {} : { launchOptions: { executablePath } }),
  },
  webServer: {
    // A run that has a port of its own may have other runs beside it (the processes of a CI leg), which vite's lock on one preview server per project would refuse.
    command: `npx vite preview --host 127.0.0.1 --port ${port} --strictPort${ownPort === undefined ? '' : ' --bypass-lock'}`,
    url: `http://127.0.0.1:${port}`,
    reuseExistingServer: !process.env.CI && ownPort === undefined,
  },
  projects: [{ name: 'chromium', use: { ...devices['Desktop Chrome'] } }],
})
