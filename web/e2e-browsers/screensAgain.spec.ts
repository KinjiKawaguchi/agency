import { expect, test, type Page } from '@playwright/test'
import { enrolBrowser, resetNode } from '../e2e/helpers'

// The client itself, built, against the mock node: a screen, and a read of the node's answers, whose shared file was lost while the connection dropped for a moment.
// importAgain.spec.ts shows on a small page what each engine does there: WebKit does not bring a file that another file needs once it was lost, however often the open page asks.

// The service worker would answer for the files it keeps; here the network is what answers.
test.use({ serviceWorkers: 'block' })

/** A plugin that is on and attached nowhere, so that a unit with no target offers it. */
const UPTIME = { id: 'uptime', label: 'Uptime', reads: 'Reads response time.', isOn: true, attachedTo: [], settings: [], rules: [], outputs: [{ id: 'delay', label: 'Response time', unit: 'seconds' }] }

/** Drops every request for a script whose path `isLost` names, until `mend` is called. `lost` are the files that were asked for and dropped. */
async function dropping(page: Page, isLost: (path: string) => boolean): Promise<{ lost: Set<string>; mend: () => void }> {
  const lost = new Set<string>()
  let isMended = false
  await page.route(/\/assets\/[^/]+\.js$/, (route) => {
    const path = new URL(route.request().url()).pathname
    if (isMended || !isLost(path)) return route.continue()
    lost.add(path)
    return route.abort('connectionreset')
  })
  return { lost, mend: () => { isMended = true } }
}

/** Marks the page that is open, and says later whether it is still the same one. */
async function markOpen(page: Page): Promise<() => Promise<boolean>> {
  await page.evaluate(() => { document.documentElement.dataset.opened = 'once' })
  return () => page.evaluate(() => document.documentElement.dataset.opened === 'once')
}

test('the first press brings a screen whose shared files were lost, and the page is not loaded anew', async ({ page, request }) => {
  await resetNode(request, { chart: 'sample' })
  await page.goto('/talk')
  await expect(page.getByRole('navigation', { name: 'Main menu' })).toBeVisible()
  await page.waitForLoadState('networkidle')
  const isSame = await markOpen(page)
  const { lost, mend } = await dropping(page, (path) => !path.includes('/UnitsPage-'))
  await page.getByRole('navigation', { name: 'Main menu' }).getByRole('link', { name: 'Organization' }).click()
  const notice = page.getByRole('alert')
  await expect(notice).toContainText('This page could not be loaded.')
  expect(lost.size).toBeGreaterThan(0)
  mend()
  await notice.getByRole('button', { name: 'Load again' }).click()
  await expect(page.getByRole('region', { name: 'Units', exact: true })).toBeVisible()
  await expect(notice).toHaveCount(0)
  expect(await isSame()).toBe(true)
})

test('the plugins that can be added come once the file that reads them can be had again', async ({ page, request }) => {
  test.setTimeout(60_000)
  await resetNode(request, { chart: 'sample', plugins: 'sample' })
  await enrolBrowser(page, request)
  await page.route('**/api/plugins', (route) => route.fulfill({ json: { plugins: [UPTIME] } }))
  await page.route('**/api/orgs/acme/units/*/plugins*', (route) => route.fulfill({ json: { org: 'acme', unit: 'app', panels: [] } }))
  const { lost, mend } = await dropping(page, (path) => path.includes('/pluginsAnswers-'))
  await page.goto('/org/acme/app?tab=goal')
  await expect.poll(() => lost.size).toBeGreaterThan(0)
  await expect(page.getByText('Cannot connect to the home node.')).toHaveCount(0)
  mend()
  await expect(page.getByRole('heading', { name: 'Add a plugin', exact: true })).toBeVisible({ timeout: 30_000 })
  await expect(page.getByText('Cannot connect to the home node.')).toHaveCount(0)
})
