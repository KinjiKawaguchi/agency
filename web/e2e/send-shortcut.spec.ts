import { expect, test, type Page } from '@playwright/test'
import { decisionsTaken, enrolBrowser, resetNode, trackErrors } from './helpers'
import { hearInPage, withStandInRecognition } from './standInRecognition'

// The button that sends names a shortcut: it sends from everywhere in the open request beside a page and in the box to write of the chat, and from nowhere outside them.

const PROPOSAL = 'acme:app:r-20261124-113000-c3d4'
const SEND = 'ControlOrMeta+Enter'

let errors: () => string[]
test.beforeEach(({ page }) => { errors = trackErrors(page) })
test.afterEach(() => expect(errors()).toEqual([]))

/** The proposal beside the talk, with Approve picked and words written. */
async function writtenBesideTheTalk(page: Page) {
  await page.goto(`/talk?request=${PROPOSAL}`)
  const side = page.getByRole('complementary', { name: 'Add a second frontend agent' })
  await side.locator('label.inbox-option').filter({ hasText: 'Approve' }).click()
  await side.getByRole('textbox', { name: /^Comment/ }).fill('Start next week.')
  return side
}

/** A press with the focus on nothing: no box has the key. */
async function pressOutside(page: Page): Promise<void> {
  await page.evaluate(() => (document.activeElement as HTMLElement | null)?.blur())
  await expect(page.locator('body')).toBeFocused()
  await page.keyboard.press(SEND)
}

test('sends the open request beside a page after a click on its title, and not from the page', async ({ page, request }) => {
  await resetNode(request)
  await enrolBrowser(page, request)
  const side = await writtenBesideTheTalk(page)
  await pressOutside(page)
  await side.getByRole('heading', { name: 'Add a second frontend agent' }).click()
  await page.keyboard.press(SEND)
  // One decision in all: the press outside, which came first, sent none.
  await decisionsTaken(page, request, 1)
  expect(JSON.stringify(await (await request.get('/__mock/envelopes')).json())).toContain('Start next week.')
})

test('brings a button that is out of view there first, and sends with the next press', async ({ page, request }) => {
  await page.setViewportSize({ width: 1280, height: 420 })
  await resetNode(request)
  await enrolBrowser(page, request)
  const side = await writtenBesideTheTalk(page)
  const decide = side.getByRole('button', { name: 'Decide with “Approve”' })
  await side.locator('.beside-body').evaluate((body) => { body.scrollTop = 0 })
  await side.getByRole('heading', { name: 'Add a second frontend agent' }).click()
  await expect(decide).not.toBeInViewport()
  await page.keyboard.press(SEND)
  await expect(decide).toBeInViewport({ ratio: 1 })
  expect(await (await request.get('/__mock/envelopes')).json()).toEqual([])
  await page.keyboard.press(SEND)
  await decisionsTaken(page, request, 1)
})

test('sends nothing from the question about the voice, and right after it is answered with yes', async ({ page, request }) => {
  await resetNode(request)
  await withStandInRecognition(page, false, 50)
  await enrolBrowser(page, request)
  const side = await writtenBesideTheTalk(page)
  const mic = side.getByRole('button', { name: 'Voice input' })
  await mic.click()
  const asked = page.getByRole('alertdialog')
  await asked.focus()
  await expect(asked).toBeFocused()
  await page.keyboard.press(SEND)
  await expect(asked).toBeVisible()
  await asked.getByRole('button', { name: 'Agree and turn on' }).click()
  await page.keyboard.press(SEND)
  // One decision in all: the press on the question, which came first, sent none.
  await decisionsTaken(page, request, 1)
  expect(JSON.stringify(await (await request.get('/__mock/envelopes')).json())).toContain('Start next week.')
})

test('sends a message from the microphone after dictating in the chat, and not from outside the box', async ({ page, request }) => {
  await resetNode(request, { conversations: true })
  await withStandInRecognition(page, true, 50)
  await enrolBrowser(page, request)
  const sent: string[] = []
  page.on('request', (one) => { if (one.method() === 'POST' && one.url().endsWith('/messages')) sent.push(one.postData() ?? '') })
  await page.goto('/talk/acme/app/lead')
  await page.getByRole('button', { name: 'Voice input' }).click()
  const stop = page.getByRole('button', { name: 'Stop voice input' })
  await expect(stop).toHaveAttribute('aria-pressed', 'true')
  await hearInPage(page, 'Check the build.', false)
  const field = page.getByRole('textbox', { name: 'Message to Lead' })
  await expect(field).toHaveValue('Check the build.')
  await expect(page.getByRole('button', { name: /^Send \(/ })).toBeEnabled()
  await pressOutside(page)
  await stop.focus()
  await page.keyboard.press(SEND)
  await expect(field).toHaveValue('')
  await expect.poll(() => sent.length).toBe(1)
  expect(sent[0]).toContain('Check the build.')
})
