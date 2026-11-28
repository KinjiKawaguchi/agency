import { defineConfig, devices } from '@playwright/test'

// Runs the browser against real nodes that the tests start themselves (`e2e-nodes/harness.ts`), not against the mock node. It needs the built
// node (`AGENCY_BIN`, with `web/dist` embedded) and the program `script` (Linux), which gives the CLI the terminal it asks `y` at.
// AGENCY_CHROMIUM_PATH points at a headless Chromium on a machine that has one. Each node has its own home and configuration directory in its temp
// root, so nothing reaches the runner's `~/.config/agency`; `e2e-nodes/homeGuard.ts` fails a run that wrote there.
const executablePath = process.env.AGENCY_CHROMIUM_PATH

export default defineConfig({
  testDir: 'e2e-nodes',
  // Fails the run when it wrote to the runner's own `agency` configuration (root keys belong in each node's temp root).
  globalSetup: './e2e-nodes/homeGuard.ts',
  outputDir: 'e2e-nodes-results',
  fullyParallel: false,
  workers: 1,
  retries: 0,
  timeout: 60_000,
  reporter: process.env.CI ? [['github'], ['list']] : 'list',
  use: {
    trace: 'retain-on-failure',
    ...(executablePath === undefined ? {} : { launchOptions: { executablePath } }),
  },
  projects: [{ name: 'chromium', use: { ...devices['Desktop Chrome'] } }],
})
