import { expect, test, type Page } from '@playwright/test'
import { enrolBrowser, openComments, openDecide, resetNode } from './helpers'
import { withStandInRecognition } from './standInRecognition'

const QUESTION = '/desk?item=acme:app:r-20261124-110000-a1b2'

/** What of the menu to decide cannot be pressed at its middle or its left edge: something lies over it, or it is cut off. */
const covered = (page: Page): Promise<string[]> =>
  page.locator('.inbox-decide-menu').evaluate((menu) => {
    const parts = [...menu.querySelectorAll('label.inbox-option, textarea, button')].filter((part) => part.getClientRects().length > 0)
    const isSeen = (x: number, y: number): boolean => menu.contains(document.elementFromPoint(x, y))
    return parts.flatMap((part) => {
      const { left, top, width, height } = part.getBoundingClientRect()
      const middle = top + height / 2
      return [left + 3, left + width / 2, left + width - 3].every((x) => isSeen(x, middle)) ? [] : [part.textContent || part.tagName]
    })
  })

test.beforeEach(async ({ page, request }) => {
  await resetNode(request, { conversations: true })
  await withStandInRecognition(page)
  await enrolBrowser(page, request)
  await page.emulateMedia({ reducedMotion: 'reduce' })
})

for (const width of [1280, 1000, 760]) {
  test(`the menu to decide is whole beside the open comments, ${width} wide`, async ({ page }) => {
    await page.setViewportSize({ width, height: 800 })
    await page.goto(QUESTION)
    await openComments(page)
    await openDecide(page)
    await expect.poll(() => covered(page)).toEqual([])
  })
}

test('nothing lies over the menu to decide on a phone', async ({ page }) => {
  await page.setViewportSize({ width: 390, height: 844 })
  await page.goto(QUESTION)
  // The button of the talk window is what lay over the menu, and it comes later than the request.
  await expect(page.locator('.tw-pill')).toBeVisible()
  const box = await openDecide(page)
  await expect(box.getByRole('button', { name: 'Reply' })).toBeVisible()
  await expect.poll(() => covered(page)).toEqual([])
})
