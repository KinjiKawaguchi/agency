import { expect, test, type Page } from '@playwright/test'
import { enrolBrowser, pageScrollsSideways, resetNode, screenshot, stickingOut } from './helpers'

const DIRECTORY = 'e2e-screenshots'
const bar = (page: Page) => page.locator('.unit-top')
const top = async (page: Page, selector: string): Promise<number> => (await page.locator(selector).boundingBox())!.y

test('beside each other the list and the page scroll by themselves, and the bar of the page stays at the top of the window', async ({ page, request }) => {
  await resetNode(request, { chart: 'goals', outcomes: true, tickets: true })
  // Without it a line about the browser stands over the panes.
  await enrolBrowser(page, request)
  await page.setViewportSize({ width: 1280, height: 480 })
  await page.goto('/org/acme/app?tab=goal')
  await expect(page.getByRole('article', { name: 'Activation' })).toBeVisible()
  expect(await top(page, '.unit-top')).toBe(0)
  const detail = page.locator('.units-detail')
  const list = page.locator('.units-list')
  await detail.evaluate((node) => node.scrollTo({ top: 200 }))
  expect(await detail.evaluate((node) => node.scrollTop)).toBe(200)
  expect(await top(page, '.unit-top')).toBe(0)
  expect(await list.evaluate((node) => node.scrollTop)).toBe(0)
  expect(await page.evaluate(() => document.documentElement.scrollHeight - window.innerHeight)).toBeLessThanOrEqual(0)
  // The next page begins at its start.
  await page.getByRole('navigation', { name: 'Pages of App' }).getByRole('link', { name: 'Tasks' }).click()
  await expect.poll(() => detail.evaluate((node) => node.scrollTop)).toBe(0)
})

test('on a phone the bar stays at the top while the page scrolls under it, with the way back at its start', async ({ page, request }) => {
  await resetNode(request, { chart: 'goals', outcomes: true })
  await enrolBrowser(page, request)
  await page.setViewportSize({ width: 390, height: 640 })
  await page.goto('/org/acme/app?tab=goal')
  await expect(page.getByRole('article', { name: 'Activation' })).toBeVisible()
  await page.evaluate(() => window.scrollTo({ top: 200 }))
  await expect.poll(() => page.evaluate(() => window.scrollY)).toBe(200)
  expect(await top(page, '.unit-top')).toBe(0)
  const back = bar(page).getByRole('link', { name: 'Units' })
  const box = (await back.boundingBox())!
  expect(Math.min(box.width, box.height)).toBeGreaterThanOrEqual(44)
  await back.click()
  await expect(page.getByRole('group', { name: 'Tree of units' })).toBeVisible()
  await expect(page.locator('.units-detail')).toBeHidden()
})

for (const [size, viewport] of [['wide', { width: 1280, height: 800 }], ['full', { width: 1440, height: 900 }], ['phone', { width: 390, height: 844 }]] as const) {
  for (const theme of ['light', 'dark'] as const) {
    test(`the page of a team in ${theme} at ${size} width`, async ({ page, request }) => {
      await resetNode(request, { chart: 'goals', outcomes: true })
      await enrolBrowser(page, request)
      await page.setViewportSize(viewport)
      await page.goto(`/org/acme/app?tab=goal&theme=${theme}`)
      await expect(page.getByRole('article', { name: 'Activation' })).toBeVisible()
      await page.evaluate(() => document.fonts.ready)
      expect(await pageScrollsSideways(page)).toBe(false)
      expect(await stickingOut(page)).toEqual([])
      // One line for the name and one for the way: the bar is as high as it is drawn.
      expect((await page.locator('.unit-head').boundingBox())!.height).toBeLessThanOrEqual(64)
      await screenshot(page, { path: `${DIRECTORY}/org-frame-team-${theme}-${size}.png`, animations: 'disabled' })
    })

    test(`the page of a seat in ${theme} at ${size} width`, async ({ page, request }) => {
      await resetNode(request, { chart: 'sample' })
      await enrolBrowser(page, request)
      await page.setViewportSize(viewport)
      await page.goto(`/org/acme/app?seat=frank&theme=${theme}`)
      await expect(bar(page)).toBeVisible()
      expect(await pageScrollsSideways(page)).toBe(false)
      await screenshot(page, { path: `${DIRECTORY}/org-frame-seat-${theme}-${size}.png`, animations: 'disabled' })
    })
  }
}
