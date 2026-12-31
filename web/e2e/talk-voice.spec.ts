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
      const stop = page.getByRole('button', { name: 'Stop voice input' })
      await expect(stop).toHaveAttribute('aria-pressed', 'true')
      await expect(stop).toHaveAttribute('title', 'Stop voice input')
      await hearInPage(page, ' check the build', true)
      await hearInPage(page, 'and tell me what fai', false)
      await expect(field).toHaveValue('Please check the build and tell me what fai')
      await expect(page.locator('.voice-bars i')).toHaveCount(5)
      expect(await pageScrollsSideways(page)).toBe(false)
      expect(await stickingOut(page)).toEqual([])
      await screenshot(page, { path: `${DIRECTORY}/talk-voice-${theme}-${viewport.name}.png`, fullPage: true, animations: 'disabled' })

      // The owner's press takes the displayed words, including the current preview.
      expect(sent).toEqual([])
      await page.getByRole('button', { name: /^Send \(/ }).click()
      await expect.poll(() => sent.length).toBe(1)
      expect(sent[0]).toContain('Please check the build and tell me what fai')
      await expect(page.getByRole('button', { name: 'Voice input' })).toHaveAttribute('aria-pressed', 'false')
    })
  }
}

test('sends the words shown at the start of a pointer press in Chat', async ({ page, request }) => {
  await resetNode(request, { conversations: true })
  await withTalkableAgent(page)
  await withStandInRecognition(page)
  await enrolBrowser(page, request)
  await page.goto('/talk/acme/app/lead')
  const field = page.getByRole('textbox', { name: 'Message to Lead' })
  await field.fill('Please check.')
  await page.getByRole('button', { name: 'Voice input' }).click()
  await expect(page.getByRole('button', { name: 'Stop voice input' })).toHaveAttribute('aria-pressed', 'true')
  await hearInPage(page, 'the build', false)
  await expect(field).toHaveValue('Please check. the build')
  await field.focus()
  await expect(field).toHaveValue('Please check.')
  const [sent] = await Promise.all([
    page.waitForRequest((one) => one.method() === 'POST' && one.url().endsWith('/messages')),
    page.getByRole('button', { name: /^Send \(/ }).click(),
  ])
  expect(sent.postData()).toContain('Please check.')
  expect(sent.postData()).not.toContain('the build')
})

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
  await page.addInitScript(() => window.localStorage.setItem('agency.voice', JSON.stringify({ isOff: true, maySend: false })))
  await enrolBrowser(page, request)
  await page.goto('/talk/acme/app/lead')
  await page.getByRole('button', { name: 'Voice input is off. This opens its settings.' }).click()
  await expect(page).toHaveURL(/\/settings\?item=look$/)
  await expect(page.getByRole('switch', { name: 'Voice input' })).not.toBeChecked()
})

for (const theme of ['light', 'dark'] as const) {
  for (const viewport of VIEWPORTS) {
    test(`asks over the conversation before the speech is sent away, in ${theme} at ${viewport.name} width`, async ({ page, request }) => {
      await resetNode(request, { conversations: true })
      await withTalkableAgent(page)
      await withStandInRecognition(page, false)
      await page.emulateMedia({ reducedMotion: 'reduce' })
      await page.setViewportSize({ width: viewport.width, height: viewport.height })
      await enrolBrowser(page, request)
      await page.goto(`/talk/acme/app/lead?theme=${theme}`)
      const mic = page.getByRole('button', { name: 'Voice input' })
      await mic.click()
      const question = page.getByRole('alertdialog', { name: /^Send your speech to / })
      await expect(question).toBeInViewport({ ratio: 1 })
      await expect(question.getByRole('img')).toBeVisible()
      expect(await pageScrollsSideways(page)).toBe(false)
      await screenshot(page, { path: `${DIRECTORY}/voice-question-${theme}-${viewport.name}.png`, animations: 'disabled' })
      await question.getByRole('button', { name: 'Cancel' }).click()
      await expect(question).toHaveCount(0)
      await expect(mic).toHaveAttribute('aria-pressed', 'false')
      await expect(mic).toBeFocused()
      await mic.click()
      await question.getByRole('button', { name: 'Agree and turn on' }).click()
      await expect(mic).toHaveAttribute('aria-pressed', 'true')
      await hearInPage(page, 'check the build', true)
      await expect(page.getByRole('textbox', { name: 'Message to Lead' })).toHaveValue('check the build')
    })
  }
}

test('asks at the switch of the settings, and once more after voice was turned off', async ({ page, request }) => {
  await resetNode(request, {})
  await withStandInRecognition(page, false)
  await page.goto('/settings?item=look')
  const voice = page.getByRole('switch', { name: 'Voice input' })
  const question = page.getByRole('alertdialog', { name: /^Send your speech to / })
  await expect(voice).not.toBeChecked()
  for (const _time of [1, 2]) {
    await voice.click()
    await question.getByRole('button', { name: 'Agree and turn on' }).click()
    await expect(voice).toBeChecked()
    await expect(page.getByRole('group', { name: 'Language you speak in' })).toBeVisible()
    await expect(question).toHaveCount(0)
    await voice.click()
    await expect(voice).not.toBeChecked()
  }
})

test.describe('while the files of the microphone are on their way', () => {
  test.use({ serviceWorkers: 'block' })
  for (const viewport of VIEWPORTS) {
    test(`keeps its place, so that the field does not move when it comes, at ${viewport.name} width`, async ({ page, request }) => {
      await resetNode(request, { conversations: true })
      await withTalkableAgent(page)
      await withStandInRecognition(page)
      await page.setViewportSize({ width: viewport.width, height: viewport.height })
      await enrolBrowser(page, request)
      let letCome = (): void => undefined
      const isLetCome = new Promise<void>((resolve) => {
        letCome = resolve
      })
      await page.route('**/assets/voice-field-*.js', async (route) => {
        await isLetCome
        await route.continue()
      })
      const asked = page.waitForRequest('**/assets/voice-field-*.js')
      await page.goto('/talk/acme/app/lead')
      const field = page.getByRole('textbox', { name: 'Message to Lead' })
      await field.fill('Please check the build')
      await asked
      const mic = page.getByRole('button', { name: 'Voice input' })
      await expect(mic).toHaveCount(0)
      const before = await field.boundingBox()
      letCome()
      await expect(mic).toBeVisible()
      expect(await field.boundingBox()).toEqual(before)
      await expect(field).toHaveValue('Please check the build')
    })
  }
})
