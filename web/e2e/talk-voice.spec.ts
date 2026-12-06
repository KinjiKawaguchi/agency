import { mkdirSync } from 'node:fs'
import { expect, test, type Page } from '@playwright/test'
import { enrolBrowser, pageScrollsSideways, resetNode, stickingOut, trackErrors, screenshot } from './helpers'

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
    route.fulfill({ json: { agents: [{ org: 'acme', team: 'app', teamLabel: 'App', talkWith: 'lead', label: 'App lead', isAwaitingReply: false }], unavailable: [] } }),
  )
}

/**
 * A stand-in for the browser's speech recognition, which a headless browser does not have: the page starts it and the test makes it hear. It says it
 * recognizes on the device, so the page asks nothing before it listens.
 */
async function withStandInRecognition(page: Page): Promise<void> {
  await page.addInitScript(() => {
    type Result = { isFinal: boolean; 0: { transcript: string } }
    const control: { current: { onresult: ((event: unknown) => void) | null; onend: (() => void) | null } | null; started: number } = { current: null, started: 0 }
    class StandIn {
      static available = async () => 'available'
      onresult: ((event: unknown) => void) | null = null
      onerror: ((event: unknown) => void) | null = null
      onend: (() => void) | null = null
      start() {
        control.current = this
        control.started += 1
      }
      stop() {
        this.onend?.()
      }
      abort() {}
    }
    // As the browser's continuous recognition: the event holds every result of the session, and `resultIndex` is where the changed ones start.
    let session: Result[] = []
    const say = (text: string, isFinal: boolean) => {
      const open = session.findIndex((one) => !one.isFinal)
      const resultIndex = open === -1 ? session.length : open
      session = [...session.slice(0, resultIndex), Object.assign([{ transcript: text }], { isFinal }) as unknown as Result]
      control.current?.onresult?.({ resultIndex, results: Object.assign([...session], { length: session.length }) })
    }
    Object.assign(window, { SpeechRecognition: StandIn, __speech: { say, control } })
  })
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
      await page.evaluate(() => (window as unknown as { __speech: { say: (text: string, isFinal: boolean) => void } }).__speech.say(' check the build', true))
      await page.evaluate(() => (window as unknown as { __speech: { say: (text: string, isFinal: boolean) => void } }).__speech.say('and tell me what fai', false))
      await expect(field).toHaveValue('Please check the build')
      await expect(page.locator('.talk-interim')).toHaveText('and tell me what fai')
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

test('opens the voice row of the settings when the microphone is pressed with voice off', async ({ page, request }) => {
  await resetNode(request, { conversations: true })
  await withTalkableAgent(page)
  await withStandInRecognition(page)
  await page.addInitScript(() => window.localStorage.setItem('agency.voice', JSON.stringify({ isOff: true, agreedToSend: [] })))
  await enrolBrowser(page, request)
  await page.goto('/talk/acme/app/lead')
  await page.getByRole('button', { name: 'Voice input is off. This opens its settings.' }).click()
  await expect(page).toHaveURL(/\/settings\?item=voice$/)
  await expect(page.getByRole('switch', { name: 'Voice input' })).not.toBeChecked()
})
