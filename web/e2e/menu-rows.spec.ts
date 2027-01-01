import { expect, test, type Page } from '@playwright/test'
import { resetNode, trackErrors } from './helpers'

// The main menu holds the room of the rows under its entries while they are read, so that no entry moves when they come.

type Watched = Window & { menuShifts: number[] }

/** Keeps every layout shift with something of the main menu in it. */
const watchMenu = (page: Page) =>
  page.addInitScript(() => {
    const shifts: number[] = []
    ;(window as unknown as Watched).menuShifts = shifts
    new PerformanceObserver((list) => {
      for (const entry of list.getEntries() as Array<PerformanceEntry & { value: number; sources?: Array<{ node: Node | null }> }>) {
        if ((entry.sources ?? []).some(({ node }) => node instanceof Element && node.closest('nav') !== null)) shifts.push(entry.value)
      }
    }).observe({ type: 'layout-shift', buffered: true })
  })
const menuShifts = (page: Page) => page.evaluate(() => (window as unknown as Watched).menuShifts)

let errors: () => string[]
test.beforeEach(({ page }) => {
  errors = trackErrors(page)
})
test.afterEach(() => {
  expect(errors()).toEqual([])
})

for (const isFolded of [false, true]) {
  test(`moves no entry of the ${isFolded ? 'folded' : 'open'} menu when the requests are read, on a first visit and on the next`, async ({ page, request }) => {
    await resetNode(request)
    await page.setViewportSize({ width: 1280, height: 800 })
    await watchMenu(page)
    if (isFolded) await page.addInitScript(() => window.localStorage.setItem('agency.menu', 'folded'))
    for (const visit of ['first', 'next']) {
      await page.goto('/desk')
      await expect(page.locator('.inbox').getByRole('option').first()).toBeVisible()
      if (!isFolded) await expect(page.getByRole('navigation').getByRole('list', { name: /waiting for you/ })).toBeVisible()
      // Longer than the rows would take to unfold.
      await page.waitForTimeout(600)
      expect(await menuShifts(page), visit).toEqual([])
      // The next visit would cut off a worker that is still being installed, which the browser logs as an error.
      await page.evaluate(async () => void (await navigator.serviceWorker.ready))
    }
  })
}

test.describe('while one team does not answer', () => {
  // A worker would ask for the team by itself, past the address that is held here.
  test.use({ serviceWorkers: 'block' })

  test('has the requests of the other teams at once, as the inbox has', async ({ page, request }) => {
    await resetNode(request)
    await page.setViewportSize({ width: 1280, height: 800 })
    let asked = 0
    let release = () => {}
    const held = new Promise<void>((resolve) => {
      release = resolve
    })
    await page.route('**/api/orgs/acme/teams/site/view', async (route) => {
      asked += 1
      await held
      await route.continue()
    })
    await watchMenu(page)
    await page.goto('/desk')
    const rows = page.getByRole('navigation', { name: 'Main menu' }).getByRole('list', { name: /^Inbox/ }).getByRole('link')
    const titles = page.locator('.inbox').getByRole('option')
    await expect(titles.first()).toBeVisible()
    await expect(rows.first()).toBeVisible()
    expect(asked).toBe(1)
    const shown = await rows.evaluateAll((links) => links.map((link) => link.getAttribute('title')))
    expect(shown.length).toBeGreaterThan(0)
    await page.waitForTimeout(600)
    expect(await menuShifts(page)).toEqual([])
    release()
    await expect(page.getByRole('navigation', { name: 'Main menu' }).getByRole('list', { name: /waiting for you/ })).toBeVisible()
    expect(await rows.evaluateAll((links) => links.map((link) => link.getAttribute('title')))).toEqual(shown)
  })
})
