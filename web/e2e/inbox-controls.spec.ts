import { expect, test, type Page } from '@playwright/test'
import { resetNode } from './helpers'

// The search, the kinds and the two menus come after the list. Their room is held from the list's first draw: here their files are held back, and nothing may move when they come.

// The service worker would fetch the files itself, past what holds them here.
test.use({ serviceWorkers: 'block', colorScheme: 'light' })

const CONTROLS = '**/assets/InboxControls-*.js'
const VIEWPORTS = [
  { width: 1280, height: 800 },
  { width: 390, height: 844 },
]

test('an applied filter starts at the same edge as the kinds on a phone', async ({ page, request }) => {
  await resetNode(request)
  await page.setViewportSize(VIEWPORTS[1]!)
  await page.emulateMedia({ reducedMotion: 'reduce' })
  await page.goto('/desk')
  await page.getByRole('searchbox', { name: 'Search requests' }).fill('frontend')
  const firstChip = page.locator('.inbox-applied .inbox-achip').first()
  await expect(firstChip).toBeVisible()
  const [chip, kind] = await Promise.all([firstChip.boundingBox(), page.locator('.inbox-kinds button').first().boundingBox()])
  expect(chip!.x).toBe(kind!.x)
})

test('keeps the match count in view beside a long search on a phone', async ({ page, request }) => {
  await resetNode(request)
  await page.setViewportSize(VIEWPORTS[1]!)
  await page.emulateMedia({ reducedMotion: 'reduce' })
  await page.goto('/desk')
  await page.getByRole('searchbox', { name: 'Search requests' }).fill('Add a second frontend agent')
  const applied = page.locator('.inbox-applied')
  const count = applied.locator('.inbox-results:not(.sr-only)')
  await expect(count).toHaveText(/1 of \d+ requests match/)
  await expect.poll(async () => count.evaluate((element) => element.getBoundingClientRect().right <= element.closest('.inbox-applied')!.getBoundingClientRect().right)).toBe(true)
})

test('a chip keeps its words and the way to take all off stays whole beside a search on a phone', async ({ page, request }) => {
  await resetNode(request)
  await page.setViewportSize(VIEWPORTS[1]!)
  await page.emulateMedia({ reducedMotion: 'reduce' })
  await page.goto('/desk')
  await page.locator('.inbox-kinds button').nth(1).click()
  await page.getByRole('searchbox', { name: 'Search requests' }).fill('database')
  const applied = page.locator('.inbox-applied')
  await expect(applied.locator('.inbox-results:not(.sr-only)')).toBeVisible()
  const isWhole = (element: Element): boolean => element.scrollWidth <= element.clientWidth
  expect(await applied.locator('.inbox-achip-name').first().evaluate(isWhole)).toBe(true)
  expect(await applied.locator('.inbox-applied-chips').evaluate(isWhole)).toBe(true)
})

test('the button of an open menu is shaded, and is not once the menu is closed', async ({ page, request }) => {
  await resetNode(request)
  await page.setViewportSize(VIEWPORTS[0]!)
  await page.goto('/desk')
  const filter = page.locator('.inbox-tools .narrow-button').first()
  const ground = () => filter.evaluate((button) => getComputedStyle(button).backgroundColor)
  await expect(filter).toBeVisible()
  const closed = await ground()
  await filter.click()
  await page.mouse.move(0, 0)
  await expect.poll(ground).not.toBe(closed)
  await page.keyboard.press('Escape')
  await expect.poll(ground).toBe(closed)
})

type Shift = { value: number; at: number; moved: string[] }
type Watched = Window & { shifts: Shift[] }

/** Keeps every layout shift of the page, with what moved. */
const watchShifts = (page: Page) =>
  page.addInitScript(() => {
    const shifts: Shift[] = []
    ;(window as unknown as Watched).shifts = shifts
    new PerformanceObserver((list) => {
      for (const entry of list.getEntries() as Array<PerformanceEntry & { value: number; sources?: Array<{ node: Node | null }> }>) {
        const sources = entry.sources ?? []
        shifts.push({ value: entry.value, at: entry.startTime, moved: sources.map(({ node }) => (node instanceof Element ? node.className : String(node?.nodeName))) })
      }
    }).observe({ type: 'layout-shift', buffered: true })
  })

for (const viewport of VIEWPORTS) {
  for (const isKept of [false, true]) {
    test(`moves nothing when the controls over the list come, at ${viewport.width}px${isKept ? ', with an org kept from the last visit' : ''}`, async ({ page, request }) => {
      await resetNode(request, { moreOrgs: isKept })
      await page.setViewportSize(viewport)
      await watchShifts(page)
      if (isKept) await page.addInitScript(() => window.localStorage.setItem('agency.orgs.chosen.alice.inbox', '["lab"]'))
      let letThrough = (): void => undefined
      const held = new Promise<void>((resolve) => (letThrough = resolve))
      await page.route(CONTROLS, async (route) => {
        await held
        await route.continue()
      })
      const asked = page.waitForRequest(CONTROLS)
      await page.goto('/desk', { waitUntil: 'commit' })
      const row = page.locator('.inbox').getByRole('option').first()
      await expect(row).toBeVisible()
      await asked
      const search = page.getByRole('searchbox', { name: 'Search requests' })
      await expect(search).toHaveCount(0)
      // What else takes room as the page is read has come. With the other orgs there is a team that gives no answer, which is read again for half a minute: the bar that stands for it is under the rows.
      await expect(page.locator('.device-notice')).toBeVisible()
      await expect(page.locator('.inbox [aria-busy="true"]')).toHaveCount(isKept ? 1 : 0)
      if (isKept) await expect(page.getByRole('button', { name: 'Remove Lab' })).toBeVisible()
      const before = await row.boundingBox()
      const from = await page.evaluate(() => performance.now())

      letThrough()
      await expect(search).toBeVisible()
      await expect(page.locator('.inbox-search-shape')).toHaveCount(0)
      // A shift is told after the frame it was in.
      await page.evaluate(() => new Promise<void>((resolve) => requestAnimationFrame(() => requestAnimationFrame(() => setTimeout(resolve, 100)))))
      expect(await row.boundingBox()).toEqual(before)
      const shifts = await page.evaluate((since) => (window as unknown as Watched).shifts.filter((one) => one.at >= since), from)
      expect(shifts).toEqual([])
    })
  }
}
