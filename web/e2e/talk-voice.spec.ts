import { mkdirSync } from 'node:fs'
import { expect, test, type Page } from '@playwright/test'
import { enrolBrowser, pageScrollsSideways, resetNode, stickingOut, trackErrors, screenshot } from './helpers'
import { hearInPage, withStandInRecognition } from './standInRecognition'

const DIRECTORY = 'e2e-screenshots'
const VIEWPORTS = [
  { name: 'desktop', width: 1280, height: 900 },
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

/** The list of agents the node gives: the app team's lead, who takes messages. */
async function withTalkableAgent(page: Page): Promise<void> {
  await page.route('**/api/conversations', (route) =>
    route.fulfill({ json: { agents: [{ org: 'acme', team: 'app', teamLabel: 'App', talkWith: 'lead', label: 'App lead', takesCustody: ['browser', 'file'], isAwaitingReply: false }], unavailable: [] } }),
  )
}

for (const theme of ['light', 'dark'] as const) {
  for (const viewport of VIEWPORTS) {
    test(`speaks into the message field and sends only what the owner sends, in ${theme} at ${viewport.name} width`, async ({ page, request }) => {
      await resetNode(request, { conversations: true })
      await withTalkableAgent(page)
      await withStandInRecognition(page)
      await page.setViewportSize({ width: viewport.width, height: viewport.height })
      await enrolBrowser(page, request)
      const sent: string[] = []
      page.on('request', (one) => {
        if (one.method() === 'POST' && one.url().endsWith('/messages')) sent.push(one.postData() ?? '')
      })

      await page.goto(`/talk/acme/app/lead?theme=${theme}`)
      const field = page.getByRole('textbox', { name: 'Message to Lead' })
      await field.fill('Please')
      await page.getByRole('button', { name: 'Voice input' }).click()
      await expect(page.getByRole('button', { name: 'Voice input' })).toHaveAttribute('aria-pressed', 'true')
      await hearInPage(page, ' check the build', true)
      await hearInPage(page, 'and tell me what fai', false)
      await expect(field).toHaveValue('Please check the build and tell me what fai')
      await expect(page.locator('.talk-bars i')).toHaveCount(5)
      expect(await pageScrollsSideways(page)).toBe(false)
      expect(await stickingOut(page)).toEqual([])
      await screenshot(page, { path: `${DIRECTORY}/talk-voice-${theme}-${viewport.name}.png`, fullPage: true, animations: 'disabled' })

      // Nothing was sent by the recognition: only the owner's press does that, with what is in the field and not what is still guessed.
      expect(sent).toEqual([])
      await page.getByRole('button', { name: /^Send \(/ }).click()
      await expect.poll(() => sent.length).toBe(1)
      expect(sent[0]).toContain('Please check the build')
      expect(sent[0]).not.toContain('what fai')
      await expect(page.getByRole('button', { name: 'Voice input' })).toHaveAttribute('aria-pressed', 'false')
    })
  }
}

test('draws no microphone in a browser that has no speech recognition', async ({ page, request }) => {
  await resetNode(request, { conversations: true })
  await withTalkableAgent(page)
  // Chromium has the recognition itself: this is a browser that has none, as Firefox has none.
  await page.addInitScript(() => {
    Reflect.deleteProperty(window, 'SpeechRecognition')
    Reflect.deleteProperty(window, 'webkitSpeechRecognition')
  })
  await page.goto('/talk/acme/app/lead')
  await expect(page.getByRole('textbox', { name: 'Message to Lead' })).toBeVisible()
  await expect(page.getByRole('button', { name: 'Voice input' })).toHaveCount(0)
})

test('opens the settings’ page of input when the microphone is pressed with voice off', async ({ page, request }) => {
  await resetNode(request, { conversations: true })
  await withTalkableAgent(page)
  await withStandInRecognition(page)
  await page.addInitScript(() => window.localStorage.setItem('agency.voice', JSON.stringify({ isOff: true, agreedToSend: [] })))
  await enrolBrowser(page, request)
  await page.goto('/talk/acme/app/lead')
  await page.getByRole('button', { name: 'Voice input is off. This opens its settings.' }).click()
  await expect(page).toHaveURL(/\/settings\?item=look$/)
  await expect(page.getByRole('switch', { name: 'Voice input' })).not.toBeChecked()
})
