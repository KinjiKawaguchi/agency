import { mkdirSync } from 'node:fs'
import { expect, test } from '@playwright/test'
import { pageScrollsSideways, resetNode, trackErrors, screenshot } from './helpers'

// A link to a request the inbox does not hold says so; it does not open another request in its place.
const DIRECTORY = 'e2e-screenshots'
const CASES = [
  { locale: 'en', theme: 'light', viewport: { name: 'wide', width: 1440, height: 1000 }, says: 'This request is not in the inbox. It was decided, or it no longer waits for your answer.' },
  { locale: 'ja', theme: 'dark', viewport: { name: 'phone', width: 375, height: 812 }, says: 'このリクエストは、インボックスにありません。決定されたか、あなたの返事を待たなくなりました。' },
  { locale: 'en', theme: 'dark', viewport: { name: 'phone', width: 375, height: 812 }, says: 'This request is not in the inbox. It was decided, or it no longer waits for your answer.' },
  { locale: 'ja', theme: 'light', viewport: { name: 'wide', width: 1440, height: 1000 }, says: 'このリクエストは、インボックスにありません。決定されたか、あなたの返事を待たなくなりました。' },
] as const

for (const one of CASES) {
  test(`says a request is not in the inbox, ${one.locale} at ${one.viewport.name} width in ${one.theme}`, async ({ page, request }) => {
    mkdirSync(DIRECTORY, { recursive: true })
    const errors = trackErrors(page)
    await resetNode(request, { chart: 'sample' })
    await page.setViewportSize(one.viewport)
    await page.goto(`/desk?item=acme%3Aapp%3Ar-gone&lang=${one.locale}&theme=${one.theme}`)
    await expect(page.getByText(one.says)).toBeVisible()
    await expect(page.locator('article.inbox-item').getByRole('heading')).toHaveCount(0)
    expect(await pageScrollsSideways(page)).toBe(false)
    await screenshot(page, { path: `${DIRECTORY}/inbox-missing-request-${one.locale}-${one.viewport.name}-${one.theme}.png`, animations: 'disabled' })
    expect(errors()).toEqual([])
  })
}
