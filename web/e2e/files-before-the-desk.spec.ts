import { expect, test } from '@playwright/test'
import { resetNode } from './helpers'

declare global {
  interface Window {
    __firstRequestDrawnAt?: number
  }
}

/** How many files and answers the page may ask for before it draws the first request: each one costs the browser a turn of its own, however small it is (web/vite/sharedParts.ts). */
const MOST_ASKED_BEFORE_THE_DESK = 41

test('asks for few files before it draws the first request of the desk', async ({ page, request }) => {
  await resetNode(request)
  await page.addInitScript(() => {
    const seen = new MutationObserver(() => {
      if (document.querySelector('[role="option"]') === null) return
      window.__firstRequestDrawnAt = performance.now()
      seen.disconnect()
    })
    seen.observe(document, { childList: true, subtree: true })
  })
  await page.goto('/desk', { waitUntil: 'commit' })
  await page.waitForFunction(() => window.__firstRequestDrawnAt !== undefined, undefined, { timeout: 60_000 })
  const asked = await page.evaluate(() => (performance.getEntriesByType('resource') as PerformanceResourceTiming[]).filter((one) => one.startTime < (window.__firstRequestDrawnAt ?? 0)).map((one) => new URL(one.name).pathname))
  expect(asked.filter((path) => path.endsWith('.js')).length, 'the scripts were recorded').toBeGreaterThan(1)
  expect(asked.length, asked.join('\n')).toBeLessThanOrEqual(MOST_ASKED_BEFORE_THE_DESK)
})
