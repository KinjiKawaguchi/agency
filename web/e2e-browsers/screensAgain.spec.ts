import { expect, test, type APIRequestContext, type Page } from '@playwright/test'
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

/** Opens the targets of a unit that offers a plugin, with the file lost that reads the list of plugins. */
async function openWithoutPlugins(page: Page, request: APIRequestContext) {
  await resetNode(request, { chart: 'sample', plugins: 'sample' })
  await enrolBrowser(page, request)
  await page.route('**/api/plugins', (route) => route.fulfill({ json: { plugins: [UPTIME] } }))
  await page.route('**/api/orgs/acme/units/*/plugins*', (route) => route.fulfill({ json: { org: 'acme', unit: 'app', panels: [] } }))
  const dropped = await dropping(page, (path) => path.includes('/pluginsAnswers-'))
  await page.goto('/org/acme/app?tab=goal')
  await expect.poll(() => dropped.lost.size).toBeGreaterThan(0)
  return { ...dropped, list: page.getByRole('heading', { name: 'Add a plugin', exact: true }) }
}

const expectReachable = async (page: Page): Promise<void> => {
  for (const words of ['Cannot connect to the home node.', 'The node cannot be reached. Try again in a moment.']) await expect(page.getByText(words)).toHaveCount(0)
}

test('the plugins that can be added come by themselves once the file that reads them can be had again', async ({ page, request }) => {
  const { list, mend } = await openWithoutPlugins(page, request)
  await expectReachable(page)
  mend()
  await expect(list).toBeVisible({ timeout: 15_000 })
  await expectReachable(page)
})

test('where the file that reads the plugins stays lost, the page says so and not that the node is out of reach, and one press brings them', async ({ page, request }) => {
  // The page tries again by itself for half a minute before it says so: its clock is run ahead.
  await page.clock.install()
  const { list, mend } = await openWithoutPlugins(page, request)
  const notice = page.getByRole('region', { name: 'Plugins', exact: true }).getByRole('alert')
  await expect(async () => {
    await page.clock.runFor(5_000)
    await expect(notice).toBeVisible({ timeout: 200 })
  }).toPass({ timeout: 20_000 })
  await expect(notice).toContainText('This part could not be loaded.')
  await expectReachable(page)
  const isSame = await markOpen(page)
  mend()
  await notice.getByRole('button', { name: 'Load again' }).click()
  await expect(list).toBeVisible()
  await expect(notice).toHaveCount(0)
  expect(await isSame()).toBe(true)
})
