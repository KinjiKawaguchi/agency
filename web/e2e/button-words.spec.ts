import { mkdirSync } from 'node:fs'
import { expect, test, type Locator, type Page } from '@playwright/test'
import { pageScrollsSideways, resetNode, screenshot, stickingOut, waitOnClock } from './helpers'

// The button beside a sentence that says what could not be read: its words stay on one line inside it, and the sentence wraps.

const DIRECTORY = 'e2e-screenshots'
const NOT_READY = { status: 503, contentType: 'application/json', body: JSON.stringify({ error: 'The view is not ready.' }) }
const AGAIN = { en: 'Try again', ja: 'もう一度試す' } as const

const PLACES = [
  { name: 'timeline', path: '/org/acme/app?person=app-lead', read: '**/api/orgs/acme/teams/app/timelines', part: '.tl-failed', height: 34 },
  { name: 'part of a page', path: '/org/acme/app?tab=tasks', read: '**/api/orgs/acme/tickets', part: '.region-failed', height: 30 },
] as const

test.beforeEach(async ({ page, request }) => {
  mkdirSync(DIRECTORY, { recursive: true })
  await resetNode(request, { chart: 'sample', tickets: true, timelines: true })
  await page.route('**/api/orgs/acme/teams/app/view', async (route) => {
    const team = await (await route.fetch()).json()
    await route.fulfill({ json: { ...team, agentParties: [{ name: 'lead', id: 'app-lead' }] } })
  })
  await page.clock.install()
})

/** How many lines the words of `part` are drawn on, and whether each of them is within its box. */
const wordsOf = (part: Locator): Promise<{ lines: number; isInside: boolean }> =>
  part.evaluate((node) => {
    const range = document.createRange()
    range.selectNodeContents(node)
    const words = [...range.getClientRects()]
    const box = node.getBoundingClientRect()
    return { lines: new Set(words.map(({ top }) => Math.round(top))).size, isInside: words.every((word) => word.top >= box.top && word.bottom <= box.bottom && word.left >= box.left && word.right <= box.right) }
  })

/** Opens the place and waits until its read has failed for good. */
async function failedPart(page: Page, place: (typeof PLACES)[number], look: string): Promise<Locator> {
  await page.route(place.read, (route) => route.fulfill(NOT_READY))
  await page.goto(`${place.path}&${look}`)
  const part = page.locator(place.part)
  await waitOnClock(page, () => part.isVisible())
  await page.evaluate(() => document.fonts.ready)
  return part
}

for (const place of PLACES) {
  for (const lang of ['en', 'ja'] as const) {
    test(`the words of the button stay on one line where the ${place.name} could not be read, in ${lang}`, async ({ page }) => {
      await page.setViewportSize({ width: 320, height: 844 })
      const part = await failedPart(page, place, `lang=${lang}`)
      const button = part.getByRole('button', { name: AGAIN[lang] })
      const widthOf = async () => (await button.boundingBox())?.width
      // As wide as its words are with nothing beside them.
      const whole = await button.evaluate((node) => {
        const alone = node.cloneNode(true) as HTMLElement
        alone.style.position = 'absolute'
        node.after(alone)
        const { width } = alone.getBoundingClientRect()
        alone.remove()
        return width
      })
      for (const width of [320, 390, 820]) {
        await page.setViewportSize({ width, height: 844 })
        expect(await wordsOf(button), `the words at ${width} px`).toEqual({ lines: 1, isInside: true })
        await expect.poll(async () => (await button.boundingBox())?.height, { message: `the height at ${width} px` }).toBe(place.height)
        expect(await widthOf(), `the width at ${width} px`).toBeCloseTo(whole, 1)
        expect(await pageScrollsSideways(page)).toBe(false)
        expect(await stickingOut(page)).toEqual([])
        await screenshot(page, { path: `${DIRECTORY}/button-words-${place.part.slice(1)}-${lang}-${width}.png`, animations: 'disabled' })
      }
    })
  }
}
