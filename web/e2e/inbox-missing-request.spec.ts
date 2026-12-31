import { mkdirSync } from 'node:fs'
import { expect, test } from '@playwright/test'
import { pageScrollsSideways, resetNode, trackErrors, screenshot } from './helpers'

// A link to a request the inbox does not hold says so; it does not open another request in its place.
const DIRECTORY = 'e2e-screenshots'
const CASES = [
  { locale: 'en', theme: 'light', viewport: { name: 'wide', width: 1440, height: 1000 }, says: 'This request is not in the inbox' },
  { locale: 'ja', theme: 'dark', viewport: { name: 'phone', width: 390, height: 844 }, says: 'このリクエストはありません' },
  { locale: 'en', theme: 'dark', viewport: { name: 'phone', width: 390, height: 844 }, says: 'This request is not in the inbox' },
  { locale: 'ja', theme: 'light', viewport: { name: 'wide', width: 1440, height: 1000 }, says: 'このリクエストはありません' },
] as const

for (const one of CASES) {
  test(`says a request is not in the inbox, ${one.locale} at ${one.viewport.name} width in ${one.theme}`, async ({ page, request }) => {
    mkdirSync(DIRECTORY, { recursive: true })
    const errors = trackErrors(page)
    await resetNode(request, { chart: 'sample' })
    await page.setViewportSize(one.viewport)
    await page.goto(`/desk?item=acme%3Aapp%3Ar-gone&lang=${one.locale}&theme=${one.theme}`)
    const notice = page.locator('article.inbox-item .framed-notice')
    await expect(notice.getByText(one.says)).toBeVisible()
    await expect(notice.getByText(one.locale === 'ja' ? 'ほかの場所で決めたか、送った人が取り下げたか、あなたの返信を待たなくなった可能性があります。' : 'It may have been decided elsewhere, withdrawn, or no longer be waiting for you.')).toBeVisible()
    await expect(page.locator('article.inbox-item').getByRole('heading')).toHaveCount(0)
    expect(await pageScrollsSideways(page)).toBe(false)
    await screenshot(page, { path: `${DIRECTORY}/inbox-missing-request-${one.locale}-${one.viewport.name}-${one.theme}.png`, animations: 'disabled' })
    await page.getByRole('button', { name: one.locale === 'ja' ? '一覧に戻る' : 'Back to the Inbox' }).click()
    await expect(page.locator('article.inbox-item')).toHaveCount(0)
    await expect(page.getByRole('listbox').first()).toBeVisible()
    expect(errors()).toEqual([])
  })
}
