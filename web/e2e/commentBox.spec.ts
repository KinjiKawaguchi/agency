import { expect, test, type Page } from '@playwright/test'
import { enrolBrowser, resetNode, openComments, showFirstRequest } from './helpers'

const SIZES = [
  { name: 'phone', width: 390, height: 844 },
  { name: 'wide', width: 900, height: 800 },
] as const

/** Gives every request a long thread, so that its comments are longer than the page. */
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
  test(`the box to comment stays at the foot of the screen, or on the main menu's bar, at ${size.name} width, whatever has been read`, async ({ page, request }) => {
    await resetNode(request)
    await enrolBrowser(page, request)
    await withLongThread(page)
    await page.setViewportSize({ width: size.width, height: size.height })
    await page.goto('/desk')
    await showFirstRequest(page)
    const drawer = await openComments(page)
    const box = page.locator('.page-drawer-foot')
    const at = (await drawer.boundingBox())!
    await page.mouse.move(at.x + at.width / 2, at.y + 200)
    for (const distance of [1800, 600, 5000]) {
      await page.mouse.wheel(0, distance)
      await expect(box).toBeVisible()
      // The box's lower edge is the screen's, or the top of the main menu's bar where that stands at the foot (two pixels are allowed for rounding), with no page showing beneath it.
      const foot = (await page.locator('[data-slot="sidebar"]').evaluate((rail) => (getComputedStyle(rail).position === 'fixed' ? rail.getBoundingClientRect().top : null))) ?? size.height
      await expect.poll(async () => Math.abs(foot - ((await box.boundingBox())?.y ?? 0) - ((await box.boundingBox())?.height ?? 0)), { timeout: 5_000 }).toBeLessThanOrEqual(2)
    }
  })
}
