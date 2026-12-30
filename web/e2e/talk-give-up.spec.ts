import { mkdirSync } from 'node:fs'
import { expect, test } from '@playwright/test'
import { enrolBrowser, pageScrollsSideways, resetNode, trackErrors, screenshot } from './helpers'

// The conversation explains the one-hour sending window and gives the words back to the composer.

const DIRECTORY = 'e2e-screenshots'
const VIEWPORTS = [
  { name: 'wide', width: 1280, height: 800 },
  { name: '390', width: 390, height: 800 },
] as const

let errors: () => string[]
test.beforeEach(({ page }) => {
  mkdirSync(DIRECTORY, { recursive: true })
  errors = trackErrors(page)
})
test.afterEach(() => {
  expect(errors().filter((line) => !/Failed to load resource|ERR_FAILED|net::/i.test(line))).toEqual([])
})

for (const lang of ['en', 'ja'] as const) {
  for (const theme of ['light', 'dark'] as const) {
    for (const viewport of VIEWPORTS) {
      test(`shows a message whose sending window ended in ${lang} ${theme} at ${viewport.name} width`, async ({ page, request }) => {
        await resetNode(request, { chart: 'sample', conversations: true })
        const createdAt = new Date(Date.now() - 2 * 3_600_000).toISOString()
        const id = 'c0c1c2c3c4c5c6c7c8c9cacbcccdcecf'
        const signed = { body: { id, org: 'acme', team: 'app', to: 'lead', text: 'Please pause the deploy.', account: 'alice', at: createdAt }, signer: 'x', signature: 'sig' }
        let posts = 0
        await page.route('**/api/orgs/acme/teams/app/messages', (route) => {
          posts += 1
          return route.abort('failed')
        })
        await page.setViewportSize({ width: viewport.width, height: viewport.height })
        await enrolBrowser(page, request)
        // Kept after the browser is added.
        await page.evaluate(
          (entry) => window.localStorage.setItem('agency.outbox', JSON.stringify([entry])),
          { kind: 'message', id, org: 'acme', team: 'app', itemKey: `message:acme:app:${id}`, itemTitle: 'Message to Lead', text: 'Please pause the deploy.', draft: { text: 'Please pause the deploy.', choice: null }, signed, talkWith: 'lead', agentLabel: 'Lead', createdAt, attempts: 5, phase: 'retrying', nextAt: new Date(Date.now() - 1000).toISOString(), reason: 'Failed to fetch' },
        )
        await page.goto(`/talk/acme/app/lead?theme=${theme}&lang=${lang}`)
        const row = page.locator('.talk-thread li.is-kept')
        const name = lang === 'en' ? 'Not sent' : '送れませんでした'
        await row.getByRole('button', { name, exact: true }).click()
        const why = row.locator('[data-slot="info-content"]')
        await expect(why).toBeVisible()
        await expect(why).toHaveText(lang === 'en' ? 'The message’s one-hour sending window has ended.' : 'メッセージの送信期限の1時間を過ぎました。')
        expect(await pageScrollsSideways(page)).toBe(false)
        await screenshot(page, { path: `${DIRECTORY}/talk-give-up-${lang}-${theme}-${viewport.name}.png`, animations: 'disabled' })
        await row.getByRole('button', { name: lang === 'en' ? 'Write again' : '書き直す' }).click()
        await expect(page.getByRole('textbox').last()).toHaveValue('Please pause the deploy.')
        expect(posts).toBe(0)
      })
    }
  }
}
