import { mkdirSync } from 'node:fs'
import { expect, test } from '@playwright/test'
import { enrolBrowser, pageScrollsSideways, resetNode, trackErrors, screenshot } from './helpers'

// The subscriptions in the home node's row of the settings: a card for each, a bar for each window and one line of facts under it. The layout that jsdom cannot see, and the screenshots for review.
const DIRECTORY = 'e2e-screenshots'
const WIDTHS = [
  { name: 'wide', width: 1100, height: 900 },
  { name: 'phone', width: 390, height: 844 },
] as const

let errors: () => string[]

test.beforeEach(({ page }) => {
  mkdirSync(DIRECTORY, { recursive: true })
  errors = trackErrors(page)
})

test.afterEach(() => {
  expect(errors()).toEqual([])
})

for (const lang of ['en', 'ja'] as const) {
  for (const theme of ['light', 'dark'] as const) {
    for (const width of WIDTHS) {
      test(`the home node's row lists the subscriptions with a bar for each window, in ${lang} ${theme} at ${width.name} width`, async ({ page, request }) => {
        await resetNode(request, {})
        await enrolBrowser(page, request)
        await page.setViewportSize({ width: width.width, height: width.height })
        await page.goto(`/settings?item=node&theme=${theme}&lang=${lang}`)
        const heading = page.getByRole('heading', { level: 3, name: lang === 'en' ? 'Subscriptions' : '契約' })
        await expect(heading).toBeVisible()
        const cards = page.locator('.sub-card')
        await expect(cards).toHaveCount(2)
        await expect(page.getByRole('meter')).toHaveCount(3)
        await expect(page.locator('.sub-facts').first()).toBeVisible()
        for (const box of await cards.all()) {
          const frame = (await box.boundingBox())!
          expect(frame.x + frame.width).toBeLessThanOrEqual(width.width + 1)
        }
        expect(await pageScrollsSideways(page)).toBe(false)
        await screenshot(page, { path: `${DIRECTORY}/settings-subscriptions-${lang}-${theme}-${width.name}.png`, animations: 'disabled', fullPage: true })
      })
    }
  }
}
