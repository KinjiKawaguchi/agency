import { expect, test, type Page } from '@playwright/test'
import { enrolBrowser, resetNode, showFirstRequest } from './helpers'

const SIZES = [
  { name: 'phone', width: 390, height: 844 },
  { name: 'wide', width: 900, height: 800 },
] as const

/** Gives every request a long thread, so that the box to decide is read past. */
async function withLongThread(page: Page): Promise<void> {
  await page.route('**/api/orgs/*/teams/*/view', async (route) => {
    const response = await route.fetch()
    const body = (await response.json()) as { view: { requests: Array<{ thread?: unknown[] }> } }
    const long = Array.from({ length: 40 }, (_, index) => ({ from: index % 2 === 0 ? 'owner' : 'lead', ...(index % 2 === 0 ? { by: 'owner' } : {}), text: `Post ${index + 1}`, at: `2026-11-24T12:${String(index).padStart(2, '0')}:00Z` }))
    const requests = body.view.requests.map((request) => ({ ...request, thread: long }))
    await route.fulfill({ response, json: { ...body, view: { ...body.view, requests } } })
  })
}

for (const size of SIZES) {
  test(`the bar that keeps deciding in reach ends flush with the bottom of the screen, or of the main menu's bar, at ${size.name} width, whatever has been read`, async ({ page, request }) => {
    await resetNode(request)
    await enrolBrowser(page, request)
    await withLongThread(page)
    await page.setViewportSize({ width: size.width, height: size.height })
    await page.goto('/desk')
    await showFirstRequest(page)
    const bar = page.locator('.inbox-bar')
    // The wheel turns what is under it: the open request where it scrolls on its own (beside the list), the page elsewhere.
    const open = await page.locator('article.inbox-item').first().boundingBox()
    await page.mouse.move(open === null ? size.width / 2 : open.x + open.width / 2, open === null ? size.height / 2 : Math.min(open.y + open.height / 2, size.height / 2))
    for (const distance of [1800, 600, 5000]) {
      await page.mouse.wheel(0, distance)
      await expect(bar).toBeVisible()
      // The bar's lower edge is the screen's, or the top of the main menu's bar where that stands at the foot (two pixels are allowed for rounding), with no page showing beneath it.
      const foot = (await page.locator('[data-slot="sidebar"]').evaluate((rail) => (getComputedStyle(rail).position === 'fixed' ? rail.getBoundingClientRect().top : null))) ?? size.height
      await expect.poll(async () => foot - ((await bar.boundingBox())?.y ?? 0) - ((await bar.boundingBox())?.height ?? 0), { timeout: 5_000 }).toBeLessThanOrEqual(2)
    }
  })
}
