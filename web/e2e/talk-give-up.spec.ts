import { mkdirSync } from 'node:fs'
import { expect, test } from '@playwright/test'
import { enrolBrowser, pageScrollsSideways, resetNode, trackErrors, screenshot } from './helpers'

// A message the home node has not taken an hour after it was written: the conversation and the tray say that the node cannot be reached, with the owner's words.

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
  // The page tries the message once and the abort is the node not answering: the browser's own network error is not the page's.
  expect(errors().filter((line) => !/Failed to load resource|ERR_FAILED|net::/i.test(line))).toEqual([])
})

for (const lang of ['en', 'ja'] as const) {
  for (const theme of ['light', 'dark'] as const) {
    for (const viewport of VIEWPORTS) {
      test(`says the home node cannot be reached after the hour, in ${lang} ${theme} at ${viewport.name} width`, async ({ page, request }) => {
        await resetNode(request, { chart: 'sample', conversations: true })
        const createdAt = new Date(Date.now() - 2 * 3_600_000).toISOString()
        const id = 'c0c1c2c3c4c5c6c7c8c9cacbcccdcecf'
        const signed = { body: { id, org: 'acme', team: 'app', to: 'lead', text: 'Please pause the deploy.', account: 'alice', at: createdAt }, signer: 'x', signature: 'sig' }
        await page.route('**/api/orgs/acme/teams/app/messages', (route) => route.abort('failed'))
        await page.setViewportSize({ width: viewport.width, height: viewport.height })
        await enrolBrowser(page, request)
        // Kept after the browser is added: the tray stands over the phone's screen of the devices and would cover its button.
        await page.evaluate(
          (entry) => window.localStorage.setItem('agency.outbox', JSON.stringify([entry])),
          { kind: 'message', id, org: 'acme', team: 'app', itemKey: `message:acme:app:${id}`, itemTitle: 'Message to Lead', text: 'Please pause the deploy.', draft: { text: 'Please pause the deploy.', choice: null }, signed, talkWith: 'lead', agentLabel: 'Lead', createdAt, attempts: 5, phase: 'retrying', nextAt: new Date(Date.now() - 1000).toISOString(), reason: 'Failed to fetch' },
        )
        await page.goto(`/talk/acme/app/lead?theme=${theme}&lang=${lang}`)
        const words = lang === 'en' ? 'Not sent. The home node cannot be reached.' : '送れませんでした。ホームノードに届きません。'
        await expect(page.locator('.talk-thread li.is-kept')).toContainText(words)
        // The tray points at the conversation, where the reason is told.
        await expect(page.locator('.tray')).toContainText(lang === 'en' ? 'Not sent' : '送れませんでした')
        await expect(page.locator('.tray')).not.toContainText(lang === 'en' ? 'cannot be reached' : '届きません')
        expect(await pageScrollsSideways(page)).toBe(false)
        await screenshot(page, { path: `${DIRECTORY}/talk-give-up-${lang}-${theme}-${viewport.name}.png`, animations: 'disabled' })
      })
    }
  }
}
