import { defineConfig, devices } from '@playwright/test'

// Browser behavior that no node test can show: what Chromium, Firefox and WebKit (Safari's engine) do with a page the
// node serves. The desktop app targets Windows and Linux, so Chromium and Firefox matter first. The tests start their own servers from fixtures the node's tests write (`testdata/`), or answer the page's requests themselves.
// `screensAgain.spec.ts` opens the built client against the mock node that `vite preview` serves, as in `playwright.config.ts`; `npm run e2e:browsers` builds it. AGENCY_E2E_PORT gives a run its own preview server.
// AGENCY_CHROMIUM_PATH points at a headless Chromium on a machine that has one.
const executablePath = process.env.AGENCY_CHROMIUM_PATH
const ownPort = process.env.AGENCY_E2E_PORT
const port = ownPort === undefined ? 4173 : Number(ownPort)

export default defineConfig({
  testDir: 'e2e-browsers',
  outputDir: 'e2e-browsers-results',
  fullyParallel: false,
  workers: 1,
  retries: 0,
  reporter: process.env.CI ? [['github'], ['list']] : 'list',
  use: { baseURL: `http://127.0.0.1:${port}`, trace: 'retain-on-failure' },
  webServer: {
    command: `npx vite preview --host 127.0.0.1 --port ${port} --strictPort${ownPort === undefined ? '' : ' --bypass-lock'}`,
    url: `http://127.0.0.1:${port}`,
    reuseExistingServer: !process.env.CI && ownPort === undefined,
  },
  projects: [
    {
      name: 'chromium',
      use: { ...devices['Desktop Chrome'], ...(executablePath === undefined ? {} : { launchOptions: { executablePath } }) },
    },
    { name: 'firefox', use: { ...devices['Desktop Firefox'] } },
    { name: 'webkit', use: { ...devices['Desktop Safari'] } },
  ],
})
