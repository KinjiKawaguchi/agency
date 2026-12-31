import { mkdirSync } from 'node:fs'
import { expect, test } from '@playwright/test'
import { acceptedEnvelopes, decisionsTaken, enrolBrowser, pageScrollsSideways, resetNode, screenshot, stickingOut, trackErrors, openDecide, openComments } from './helpers'
import { hearInPage, withStandInRecognition } from './standInRecognition'

// The inbox's words take talk's voice (agency#4662): the same microphone where the browser recognizes speech, what is heard goes into the box for the owner to
// read, and only the owner's press sends it.

const DIRECTORY = 'e2e-screenshots'
const PROPOSAL_ID = 'r-20261124-113000-c3d4'
const VIEWPORTS = [
  { name: 'desktop', width: 1280, height: 900 },
  { name: 'phone', width: 390, height: 844 },
] as const

let errors: () => string[]

test.beforeEach(async ({ page, request }) => {
  mkdirSync(DIRECTORY, { recursive: true })
  await resetNode(request)
  errors = trackErrors(page)
})

test.afterEach(() => {
  expect(errors()).toEqual([])
})

for (const theme of ['light', 'dark'] as const) {
  for (const viewport of VIEWPORTS) {
    test(`speaks into the box to decide and sends only what the owner sends, in ${theme} at ${viewport.name} width`, async ({ page, request }) => {
      await withStandInRecognition(page)
      await page.setViewportSize({ width: viewport.width, height: viewport.height })
      await enrolBrowser(page, request)
      await page.goto(`/desk?theme=${theme}&item=acme:app:${PROPOSAL_ID}`)
      const paper = page.getByRole('article')
      await (await openDecide(page)).locator('label.inbox-option').filter({ hasText: 'Approve' }).click()
      const field = paper.getByRole('textbox', { name: /^Comment/ })
      await field.fill('Start')
      const mic = paper.getByRole('button', { name: 'Voice input' })
      await mic.click()
      await expect(mic).toHaveAttribute('aria-pressed', 'true')
      await hearInPage(page, 'next week', true)
      await hearInPage(page, 'with the new tea', false)
      await expect(field).toHaveValue('Start next week with the new tea')
      expect(await pageScrollsSideways(page)).toBe(false)
      expect(await stickingOut(page)).toEqual([])
      await screenshot(page, { path: `${DIRECTORY}/inbox-voice-${theme}-${viewport.name}.png`, fullPage: true, animations: 'disabled' })

      // The owner's press takes the displayed words, including the current preview.
      expect(await acceptedEnvelopes(request)).toBe(0)
      if (theme === 'dark') await page.keyboard.press('ControlOrMeta+Enter')
      else await paper.getByRole('button', { name: 'Decide with “Approve”' }).click()
      await decisionsTaken(page, request)
      const sent = JSON.stringify(await (await request.get('/__mock/envelopes')).json())
      expect(sent).toContain('Start next week with the new tea')
    })
  }
}

test('sends the words shown at the start of a pointer press in the inbox', async ({ page, request }) => {
  await withStandInRecognition(page)
  await enrolBrowser(page, request)
  await page.goto(`/desk?item=acme:app:${PROPOSAL_ID}`)
  const box = await openDecide(page)
  await box.locator('label.inbox-option').filter({ hasText: 'Approve' }).click()
  const field = box.getByRole('textbox', { name: /^Comment/ })
  await field.fill('Start next week.')
  const mic = box.getByRole('button', { name: 'Voice input' })
  await mic.click()
  await expect(mic).toHaveAttribute('aria-pressed', 'true')
  await hearInPage(page, 'with the new team', false)
  await expect(field).toHaveValue('Start next week. with the new team')
  await field.focus()
  await expect(field).toHaveValue('Start next week.')
  await box.getByRole('button', { name: 'Decide with “Approve”' }).click()
  await decisionsTaken(page, request)
  const sent = JSON.stringify(await (await request.get('/__mock/envelopes')).json())
  expect(sent).toContain('Start next week.')
  expect(sent).not.toContain('with the new team')
})

for (const send of ['button', 'shortcut'] as const) {
  test(`sends the displayed dictation beside a page with the ${send}`, async ({ page, request }) => {
    // Late, as a browser's answer is: the page is drawn anew before the voice has started.
    await withStandInRecognition(page, true, 50)
    await enrolBrowser(page, request)
    await page.goto(`/talk?request=acme:app:${PROPOSAL_ID}`)
    const side = page.getByRole('complementary', { name: 'Add a second frontend agent' })
    await side.locator('label.inbox-option').filter({ hasText: 'Approve' }).click()
    const mic = side.getByRole('button', { name: 'Voice input' })
    await mic.click()
    await expect(mic).toHaveAttribute('aria-pressed', 'true')
    await hearInPage(page, 'Start next week.', false)
    await expect(side.getByRole('textbox', { name: /^Comment/ })).toHaveValue('Start next week.')
    if (send === 'button') await side.getByRole('button', { name: 'Decide with “Approve”' }).click()
    else await page.keyboard.press('ControlOrMeta+Enter')
    await decisionsTaken(page, request)
    const sent = JSON.stringify(await (await request.get('/__mock/envelopes')).json())
    expect(sent).toContain('Start next week.')
  })
}

test('draws no microphone in the inbox in a browser that has no speech recognition', async ({ page }) => {
  await page.addInitScript(() => {
    Reflect.deleteProperty(window, 'SpeechRecognition')
    Reflect.deleteProperty(window, 'webkitSpeechRecognition')
  })
  await page.goto(`/desk?item=acme:app:${PROPOSAL_ID}`)
  await expect((await openComments(page)).getByRole('textbox', { name: 'Comment' })).toBeVisible()
  await expect(page.getByRole('button', { name: 'Voice input' })).toHaveCount(0)
})

test('asks over the box to decide, which stays with what is picked in it, and then listens', async ({ page, request }) => {
  await withStandInRecognition(page, false)
  await enrolBrowser(page, request)
  await page.goto(`/desk?item=acme:app:${PROPOSAL_ID}`)
  const box = await openDecide(page)
  const approve = box.locator('label.inbox-option').filter({ hasText: 'Approve' })
  await approve.click()
  const mic = page.getByRole('article').getByRole('button', { name: 'Voice input' })
  await mic.click()
  const question = page.getByRole('alertdialog', { name: /^Send your speech to / })
  await expect(question).toBeVisible()
  // A press beside the question, and the keys that send: the request under it takes neither.
  await page.mouse.click(5, 5)
  await page.keyboard.press('ControlOrMeta+Enter')
  await expect(question).toBeVisible()
  expect(await acceptedEnvelopes(request)).toBe(0)
  await question.getByRole('button', { name: 'Agree and turn on' }).click()
  await expect(mic).toHaveAttribute('aria-pressed', 'true')
  await expect(approve.getByRole('checkbox')).toBeChecked()
})
