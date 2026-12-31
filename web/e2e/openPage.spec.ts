import { expect, test } from '@playwright/test'
import { enrolBrowser, resetNode } from './helpers'
import { FRAME } from './pageHarness'
import { openInApp, usePageRules } from './pageRun'

// The button of the chat floats over the page one is on. Over a request that has a page of its own, it stands under the page on a phone, and is not drawn while the page has the whole window: whatever the
// page shows at its lower right corner can be read and pressed.
usePageRules()

const PAGE = '<!doctype html><html><head><title>t</title></head><body><p>Two agents cost more.</p></body></html>'

test.beforeEach(async ({ page, request }) => {
  await resetNode(request, { richRequests: true, conversations: true })
  await enrolBrowser(page, request)
  await page.emulateMedia({ reducedMotion: 'reduce' })
})

test('the button of the chat stands under a request’s page on a phone', async ({ page }) => {
  await page.setViewportSize({ width: 390, height: 844 })
  await openInApp(page, PAGE)
  await expect(page.locator('.tw-pill')).toBeVisible()
  const [frame, button] = [await page.locator(FRAME).boundingBox(), await page.locator('.tw-pill').boundingBox()]
  expect(frame?.height).toBeGreaterThan(300)
  expect((frame?.y ?? 0) + (frame?.height ?? 0)).toBeLessThanOrEqual(button?.y ?? 0)
})

test('the button of the chat is not drawn over a request’s page in full screen, and is back after it', async ({ page }) => {
  await page.setViewportSize({ width: 1280, height: 800 })
  await openInApp(page, PAGE)
  await expect(page.locator('.tw-pill')).toBeVisible()
  await page.getByRole('button', { name: 'Show this request in full screen' }).click()
  await expect(page.locator('.tw-pill')).toBeHidden()
  await page.getByRole('button', { name: 'Leave full screen' }).click()
  await expect(page.locator('.tw-pill')).toBeVisible()
})

/** A title as long as one may be: 200 characters. */
const LONG = `${'A title that its author wrote as long as a title may be, so that no head has the room for it. '.repeat(3).slice(0, 190).trimEnd()} the end`.padEnd(200, '.')

for (const { width, height } of [{ width: 1280, height: 800 }, { width: 390, height: 844 }]) {
  test(`a title the head cuts is read whole over a request’s page, which stays in view under it, ${width} wide`, async ({ page }) => {
    await page.setViewportSize({ width, height })
    await openInApp(page, PAGE, LONG)
    const title = page.locator('.page-pane > .request-whole-title')
    await expect(title).toHaveText(LONG)
    // What is not in view at once is reached by the title's own scroll: its last line is seen then, and nothing runs out at its sides.
    const isReached = await title.evaluate((line) => {
      const room = line.getBoundingClientRect()
      const lastLine = (): DOMRect => {
        const words = document.createRange()
        words.selectNodeContents(line)
        return [...words.getClientRects()].at(-1) as DOMRect
      }
      line.scrollTop = line.scrollHeight
      return { isLastSeen: lastLine().bottom <= room.bottom + 1 && lastLine().right <= room.right + 1, isInWindow: room.top >= 0 && room.bottom <= window.innerHeight, runsOver: line.scrollWidth > line.clientWidth }
    })
    expect(isReached).toMatchObject({ isLastSeen: true, isInWindow: true, runsOver: false })
    const [over, frame] = [await title.boundingBox(), await page.locator(FRAME).boundingBox()]
    expect(frame?.y).toBeGreaterThanOrEqual((over?.y ?? 0) + (over?.height ?? 0) - 1)
    expect(frame?.height).toBeGreaterThan(200)
    expect((frame?.y ?? 0) + (frame?.height ?? 0)).toBeLessThanOrEqual(height)
  })
}
