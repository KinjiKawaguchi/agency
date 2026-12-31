import { expect, test, type Page } from '@playwright/test'
import { enrolBrowser, pageScrollsSideways, resetNode, openComments, showFirstRequest } from './helpers'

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

const ABOUT = 'Which devices can send comments'
const WORDS = /^Words reach the team’s agents/

test.describe('whom the words of a comment reach', () => {
  for (const { name, width, height } of [...SIZES, { name: 'narrow', width: 320, height: 700 }]) {
    test(`is behind the mark beside the heading, inside the screen, at ${name} width`, async ({ page, request }) => {
      await resetNode(request)
      await enrolBrowser(page, request)
      await page.setViewportSize({ width, height })
      await page.goto('/desk')
      await showFirstRequest(page)
      const drawer = await openComments(page)
      const mark = drawer.getByRole('button', { name: ABOUT })
      const note = page.getByRole('dialog', { name: ABOUT })
      await expect(note).toBeHidden()
      await mark.click()
      await expect(note).toHaveText(WORDS)
      const at = (await note.boundingBox())!
      expect(at.x).toBeGreaterThanOrEqual(0)
      expect(at.x + at.width).toBeLessThanOrEqual(width)
      expect(at.y + at.height).toBeLessThanOrEqual(height)
      expect(await pageScrollsSideways(page)).toBe(false)
      await drawer.getByRole('textbox').click()
      await expect(note).toBeHidden()
      await drawer.getByRole('textbox').fill('Ship it on Friday')
      await expect(drawer.getByText(WORDS)).toBeHidden()
    })
  }

  test('is said under the box as well, once words are written, where the team is known to take none from this browser', async ({ page, request }) => {
    await resetNode(request, { conversations: true })
    await enrolBrowser(page, request)
    await page.route('**/api/conversations', async (route) => {
      const response = await route.fetch()
      const list = (await response.json()) as { agents: object[] }
      await route.fulfill({ response, json: { ...list, agents: list.agents.map((agent) => ({ ...agent, takesCustody: ['hardware'] })) } })
    })
    await page.goto('/desk')
    await showFirstRequest(page)
    const drawer = await openComments(page)
    const line = drawer.locator('.page-composer').getByText(WORDS)
    await expect(line).toHaveCount(0)
    await drawer.getByRole('textbox').fill('Ship it on Friday')
    await expect(line).toBeVisible()
    await expect(drawer.getByRole('button', { name: 'Send a comment' })).toBeEnabled()
  })
})
