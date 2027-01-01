import { expect, test, type Page } from '@playwright/test'
import { resetNode } from './helpers'

// The service worker would answer for the files it keeps; here the network is what answers.
test.use({ serviceWorkers: 'block' })

const TAB = /\/assets\/GoalTab-[^/]+\.js$/
/** Every file that carries something of the plugins, whichever the build puts it in. */
const PLUGINS = /\/assets\/Plugins?Parts?-[^/]+\.js$/
const BROKEN = 'No critical or high vulnerability alerts'
const SIZES = [{ name: 'desktop', width: 1280, height: 900 }, { name: 'phone', width: 390, height: 844 }]

const frame = (page: Page) => page.getByRole('region', { name: 'Targets', exact: true }).first()
const plugins = (page: Page) => frame(page).getByRole('region', { name: 'Plugins' })
const row = (page: Page) => plugins(page).getByRole('listitem', { name: 'Maintenance state' })
/** Where the parts under the plugins stand, once they have stood still for half a second. */
async function placesUnder(page: Page): Promise<string[]> {
  const read = () =>
    page.locator('.unit-frame section:not([aria-label="Plugins"])').evaluateAll((parts) => parts.map((part) => `${part.getAttribute('aria-label') ?? ''} ${Math.round(part.getBoundingClientRect().top)}`))
  let last = await read()
  for (let still = 0; still < 5; ) {
    await page.waitForTimeout(100)
    const now = await read()
    still = now.join() === last.join() ? still + 1 : 0
    last = now
  }
  return last
}

/** Holds files back until told. */
async function holdBack(page: Page, files: RegExp): Promise<() => void> {
  let release = (): void => undefined
  const held = new Promise<void>((resolve) => { release = resolve })
  await page.route(files, async (route) => {
    await held
    await route.continue()
  })
  return release
}

for (const { name, ...size } of SIZES) {
  test(`a unit that keeps to a plugin’s rules is never empty under its targets while files are fetched (${name})`, async ({ page, request }) => {
    await resetNode(request, { chart: 'sample', plugins: 'sample', unitPanels: 'maintenance', orgAttachments: 'maintenance' })
    await page.setViewportSize(size)
    const [releaseTab, releasePlugins] = [await holdBack(page, TAB), await holdBack(page, PLUGINS)]
    const answered = page.waitForResponse(/\/units\/web\/plugins/)
    await page.goto('/org/acme/web?tab=goal')
    await expect(frame(page).getByRole('status')).toContainText('Loading')
    await expect(frame(page).locator('.skeleton').first()).toBeVisible()
    releaseTab()
    await answered
    // What the plugin's rules say needs no other file.
    await expect(row(page).getByText(BROKEN)).toBeVisible()
    releasePlugins()
  })

  test(`nothing under the plugins moves when their files come (${name})`, async ({ page, request }) => {
    await resetNode(request, { chart: 'goals', plugins: 'sample', unitPanels: 'maintenance', orgAttachments: 'maintenance' })
    await page.setViewportSize(size)
    const release = await holdBack(page, PLUGINS)
    const answered = page.waitForResponse(/\/units\/product\/plugins/)
    await page.goto('/org/acme/product?tab=goal')
    await answered
    await expect(frame(page).getByRole('region', { name: 'Targets of the units below' })).toBeVisible()
    const before = await placesUnder(page)
    const came = page.waitForResponse(PLUGINS)
    release()
    await came
    await expect(row(page).getByText(BROKEN)).toBeVisible()
    expect(before).toHaveLength(3)
    expect(await placesUnder(page)).toEqual(before)
  })
}

test('what a plugin shows itself has the shape of loading until its files are here, and says when they are lost', async ({ page, request }) => {
  await resetNode(request, { chart: 'sample', plugins: 'sample', unitPanels: 'maintenance', orgAttachments: 'maintenance' })
  let isLost = false
  await page.route(PLUGINS, async (route) => {
    while (!isLost) await new Promise((resolve) => setTimeout(resolve, 50))
    await route.abort('internetdisconnected')
  })
  await page.goto('/org/acme/web?tab=goal')
  await row(page).getByRole('button', { name: 'Maintenance state', exact: true }).click()
  await expect(row(page).locator('.skeleton.box')).toBeVisible()
  isLost = true
  const notice = row(page).getByRole('alert')
  await expect(notice).toBeVisible()
  await expect(row(page).getByText(BROKEN)).toBeVisible()
  await page.unroute(PLUGINS)
  await notice.getByRole('button').click()
  await expect(row(page).getByRole('table')).toBeVisible()
  await expect(notice).toHaveCount(0)
})

test('files of the targets that do not come are told in their place, and one press brings them', async ({ page, request }) => {
  await resetNode(request, { chart: 'sample', plugins: 'sample', unitPanels: 'maintenance', orgAttachments: 'maintenance' })
  let isLost = true
  await page.route(TAB, (route) => (isLost ? route.abort('internetdisconnected') : route.continue()))
  await page.goto('/org/acme/web?tab=goal')
  const notice = frame(page).getByRole('alert')
  await expect(notice).toContainText('This page could not be loaded.')
  // The rest of the page stands, and nothing says that the node is out of reach.
  await expect(page.getByRole('navigation', { name: 'Web' })).toBeVisible()
  await expect(page.getByText('The node cannot be reached')).toHaveCount(0)
  isLost = false
  await notice.getByRole('button').click()
  await expect(row(page).getByText(BROKEN)).toBeVisible()
  await expect(notice).toHaveCount(0)
})
