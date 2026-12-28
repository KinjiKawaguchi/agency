import { defineConfig, devices } from '@playwright/test'

// Browser behavior that no node test can show: what Chromium, Firefox and WebKit (Safari's engine) do with a page the
// node serves. The desktop app targets Windows and Linux, so Chromium and Firefox matter first. The tests start their own servers from fixtures the node's tests write (`testdata/`), or answer the page's requests themselves, so no node runs.
// AGENCY_CHROMIUM_PATH points at a headless Chromium on a machine that has one.
const executablePath = process.env.AGENCY_CHROMIUM_PATH

export default defineConfig({
  testDir: 'e2e-browsers',
  outputDir: 'e2e-browsers-results',
  fullyParallel: false,
  workers: 1,
  retries: 0,
  reporter: process.env.CI ? [['github'], ['list']] : 'list',
  use: { trace: 'retain-on-failure' },
  projects: [
    {
      name: 'chromium',
      use: { ...devices['Desktop Chrome'], ...(executablePath === undefined ? {} : { launchOptions: { executablePath } }) },
    },
    { name: 'firefox', use: { ...devices['Desktop Firefox'] } },
    { name: 'webkit', use: { ...devices['Desktop Safari'] } },
  ],
})
