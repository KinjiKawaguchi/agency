import { expect, test, type Page } from '@playwright/test'
import { resetNode, PROPOSAL_AT, settled, withLongText } from './helpers'
import { FRAME, REQUEST } from './pageHarness'
import { withStandInRecognition } from './standInRecognition'

// The line about the teams that could not be read comes at a later read and goes at a later one. What a person is reading stays where it is: the open request, and the rows of a list
// that has been scrolled past where the line stands.

// The service worker would answer the reads itself, past what changes them here.
test.use({ serviceWorkers: 'block', colorScheme: 'light' })

for (const width of [390, 1280]) {
  test(`keeps four destinations without loading dots during a first outage at ${width}px`, async ({ page }) => {
    await withStandInRecognition(page)
    await page.setViewportSize({ width, height: 844 })
    await page.route('**/api/**', (route) => route.abort('connectionrefused'))
    await page.goto('/desk')
    await expect(page.getByText('Cannot connect to the home node.')).toBeVisible({ timeout: 15_000 })
    const menu = page.getByRole('navigation', { name: 'Main menu' })
    const links = menu.getByRole('link')
    await expect(links).toHaveText(['Inbox', 'Talk', 'Organization', 'Settings'])
    for (const link of await links.all()) await expect(link).toBeInViewport()
    await expect(menu.locator('.nav-count')).toHaveCount(0)
    for (const name of ['Talk', 'Organization', 'Settings']) {
      await menu.getByRole('link', { name: new RegExp(`^${name}`) }).click()
      await expect(page.locator('main .load-failed-mark')).toBeVisible()
      await expect(page.getByText('Cannot connect to the home node.')).toBeVisible()
      await expect(menu.locator('.nav-count')).toHaveCount(0)
    }
  })
}

const VIEWPORTS = [
  { width: 1280, height: 420 },
  { width: 390, height: 400 },
]
/** A little over the time between two reads of a team. */
const NEXT_READ = 31_000

/** The replica team of the mock, answered from then on as a copy that could not be refreshed, or as it is. */
async function changeSite(page: Page) {
  const state = { isFailing: false }
  await page.route('**/api/orgs/acme/teams/site/view', async (route) => {
    const response = await route.fetch()
    const body = (await response.json()) as { source: Record<string, unknown> }
    const source = state.isFailing ? { ...body.source, error: 'connection refused', errorCode: 'couldNotReach' } : body.source
    await route.fulfill({ response, json: { ...body, source } })
  })
  return state
}

/** Scrolls what the element scrolls in, so that the element stands at the top of the window and what was above it is out of sight. */
const scrollToRow = (page: Page) =>
  page.locator('.inbox').getByRole('option').last().evaluate((row) => row.scrollIntoView({ block: 'start' }))

for (const viewport of VIEWPORTS) {
  test(`moves no row of a scrolled list when the line comes and goes, at ${viewport.width}px`, async ({ page, request }) => {
    await resetNode(request)
    await page.setViewportSize(viewport)
    const site = await changeSite(page)
    await page.clock.install()
    await page.goto(viewport.width < 720 ? '/desk' : PROPOSAL_AT)
    const row = page.locator('.inbox').getByRole('option').last()
    await expect(row).toBeVisible()
    if (viewport.width < 720) await expect(page.locator('.device-notice')).toBeVisible()
    else await expect(page.locator('.device-notice')).toHaveCount(0)
    await scrollToRow(page)
    // What stands right over the line is out of sight, so the list is past where the line comes.
    await expect(page.locator('.inbox-top')).not.toBeInViewport()
    const before = (await row.boundingBox())!.y
    // The browser holds the rows where they are by moving what is scrolled, in whole pixels: less than one is no movement.
    const moved = async () => Math.abs((await row.boundingBox())!.y - before)
    const line = page.locator('.inbox-notices')

    site.isFailing = true
    await page.clock.fastForward(NEXT_READ)
    await expect(line).toHaveCount(1)
    await expect(line).not.toBeInViewport()
    expect(await moved()).toBeLessThan(1)

    site.isFailing = false
    await page.clock.fastForward(NEXT_READ)
    await expect(line).toHaveCount(0)
    expect(await moved()).toBeLessThan(1)
  })

  test(`does not move the open request when the line comes and goes, at ${viewport.width}px`, async ({ page, request }) => {
    await resetNode(request)
    await page.setViewportSize(viewport)
    // There is more to read than the window shows, so that one can be some way into it.
    await withLongText(page)
    const site = await changeSite(page)
    await page.clock.install()
    await page.goto('/desk')
    await page.locator('.inbox').getByRole('option').first().click()
    const open = page.getByRole('article')
    await expect(open).toBeVisible()
    await expect(open.getByRole('link', { name: 'Add this device' })).toBeVisible()
    await expect(page.locator('.device-notice')).toHaveCount(0)
    await settled(page)
    // Read some way into the request: the line comes at the top of the page, above what is out of sight.
    await page.mouse.move(viewport.width - 40, viewport.height - 80)
    await page.mouse.wheel(0, 160)
    // A wheel scrolls after the call has returned.
    await expect.poll(() => page.evaluate(() => Math.max(window.scrollY, ...Array.from(document.querySelectorAll('.desk *'), (element) => element.scrollTop)))).toBeGreaterThan(0)
    await page.clock.runFor(1000)
    const before = await open.boundingBox()

    site.isFailing = true
    await page.clock.fastForward(NEXT_READ)
    await expect(page.locator('.inbox-notices, .node-notice:not(:empty)').filter({ visible: true })).toBeInViewport({ ratio: 1 })
    expect(await open.boundingBox()).toEqual(before)

    site.isFailing = false
    await page.clock.fastForward(NEXT_READ)
    await expect(page.locator('.inbox-notices')).toHaveCount(0)
    await expect(page.locator('.node-notice:not(:empty)')).toHaveCount(0)
    expect(await open.boundingBox()).toEqual(before)
  })
}

test('leaves the foot of a page in sight on a phone, over the line', async ({ page, request }) => {
  await resetNode(request, { richRequests: true })
  await page.setViewportSize({ width: 390, height: 844 })
  // The page of the request, and a copy of its team's requests that could not be refreshed.
  await page.route('**/api/orgs/*/teams/*/view', async (route) => {
    const response = await route.fetch()
    const body = (await response.json()) as { source: Record<string, unknown>; view: { requests: Array<{ explanation?: Record<string, unknown> }> } }
    for (const { explanation } of body.view.requests) if (explanation !== undefined) explanation['page'] = { html: '<!doctype html><title>t</title><p>What to decide on.</p>', fallback: 'What to decide on.' }
    await route.fulfill({ response, json: { ...body, source: { ...body.source, error: 'connection refused', errorCode: 'couldNotReach' } } })
  })
  await page.goto(`/desk?item=${REQUEST}`)
  const line = page.locator('.node-notice')
  await expect(line).not.toBeEmpty()
  await expect(page.locator(FRAME)).toBeVisible()
  await settled(page)
  // The device is not added, which is said over the request: the screen is read to its end.
  await page.evaluate(() => window.scrollTo(0, document.documentElement.scrollHeight))
  const frame = (await page.locator(FRAME).boundingBox())!
  const said = (await line.boundingBox())!
  // The heights over it are no whole pixels.
  expect(frame.y + frame.height).toBeLessThan(said.y + 1)
})
