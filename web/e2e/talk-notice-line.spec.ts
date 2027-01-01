import { expect, test, type Page } from '@playwright/test'
import { enrolBrowser, pageScrollsSideways, resetNode } from './helpers'
import { withStandInRecognition } from './standInRecognition'

// The line over the box to write: where the way on stands when it does not fit beside the words, and the one colour of a line that says what is wrong.

const open = async (page: Page) => {
  await page.goto('/talk/acme/app/lead')
  await expect(page.getByRole('textbox', { name: 'Message to Lead' })).toBeVisible()
}

test('puts the way on at the end of its own row on a phone', async ({ page, request }) => {
  await resetNode(request, { chart: 'sample', conversations: true })
  await withStandInRecognition(page)
  await page.setViewportSize({ width: 390, height: 844 })
  await enrolBrowser(page, request)
  await open(page)
  await page.getByRole('button', { name: 'Voice input' }).click()
  await page.evaluate(() => {
    const { current } = (window as unknown as { __speech: { control: { current: { onerror: (event: unknown) => void; onend: () => void } } } }).__speech.control
    current.onerror({ error: 'language-not-supported' })
    current.onend()
  })
  const line = page.locator('.talk-notice')
  const wayOn = line.getByRole('link', { name: 'Change the language' })
  await expect(wayOn).toBeVisible()
  const [row, words, link] = await Promise.all([line.boundingBox(), line.locator('[data-slot="info"]').boundingBox(), wayOn.boundingBox()])
  expect(link!.y).toBeGreaterThan(words!.y + words!.height / 2)
  expect(row!.x + row!.width - (link!.x + link!.width)).toBeLessThanOrEqual(8)
  expect(await pageScrollsSideways(page)).toBe(false)
})

for (const colorScheme of ['light', 'dark'] as const) {
  test(`draws the mark in the red of its words when the registration cannot be read, in ${colorScheme}`, async ({ page, request }) => {
    await resetNode(request, { chart: 'sample', conversations: true })
    await page.emulateMedia({ colorScheme })
    await enrolBrowser(page, request)
    await page.route('**/api/devices', (route) => route.fulfill({ status: 422, json: { error: 'not now' } }))
    await open(page)
    const line = page.locator('.talk-notice', { hasText: 'Could not check this browser’s registration' })
    const colorOf = (selector: string) => line.locator(selector).evaluate((one) => getComputedStyle(one).color)
    await expect(line).toBeVisible()
    expect(await colorOf('svg')).toBe(await colorOf('strong'))
    expect(await colorOf('svg')).not.toBe(await line.evaluate((one) => getComputedStyle(one).color))
  })
}

test.describe('the ⓘ of a line whose card comes in a file of its own', () => {
  // The service worker would answer for the files it keeps; here the network is what answers.
  test.use({ serviceWorkers: 'block' })

  for (const when of ['once its file is here', 'while its file is on the way'] as const) {
    test(`opens at the first press, pressed ${when}`, async ({ page, request }) => {
      await resetNode(request, { chart: 'sample', conversations: true })
      await enrolBrowser(page, request)
      let release = (): void => undefined
      const held = new Promise<void>((resolve) => { release = resolve })
      let isAsked = false
      await page.route(/\/assets\/info-[^/]+\.js$/, async (route) => {
        isAsked = true
        await held
        await route.continue()
      })
      await open(page)
      const mark = page.locator('.talk-status.is-refused').getByRole('button')
      await expect(mark).toBeVisible()
      // The file is asked for ahead of the press.
      await expect.poll(() => isAsked).toBe(true)
      if (when === 'once its file is here') {
        const arrived = page.waitForResponse(/\/assets\/info-[^/]+\.js$/)
        release()
        await (await arrived).finished()
      }
      await mark.click()
      release()
      await expect(mark).toHaveAttribute('aria-expanded', 'true')
      await expect(mark).toBeFocused()
      const card = page.locator(`[id="${await mark.getAttribute('aria-controls')}"]`)
      await expect(card).toBeVisible()
      await page.keyboard.press('Escape')
      await expect(card).toBeHidden()
      await expect(mark).toBeFocused()
    })
  }

  test('opens as the mouse rests on it, and closes as the mouse leaves', async ({ page, request }) => {
    await resetNode(request, { chart: 'sample', conversations: true })
    await enrolBrowser(page, request)
    const arrived = page.waitForResponse(/\/assets\/info-[^/]+\.js$/)
    await open(page)
    await (await arrived).finished()
    const mark = page.locator('.talk-status.is-refused').getByRole('button')
    await mark.hover()
    await expect(mark).toHaveAttribute('aria-expanded', 'true')
    await page.mouse.move(5, 5)
    await expect(mark).toHaveAttribute('aria-expanded', 'false')
  })

  test('says why a message did not go once the network is gone, in a chat that had no mark before', async ({ page, context, request }) => {
    await resetNode(request, { chart: 'sample', conversations: true })
    await enrolBrowser(page, request)
    // Only what arrived: nothing in the chat has a mark.
    await page.route('**/api/orgs/acme/teams/app/conversations/lead', async (route) => {
      const response = await route.fetch()
      const answer = (await response.json()) as { entries: { kind: string; state?: string }[] }
      await route.fulfill({ response, json: { ...answer, entries: answer.entries.filter((entry) => entry.kind === 'reply' || entry.state === 'delivered') } })
    })
    // The inbox, which is fetched ahead on every page, brings the same file: here both its requests, the preload and the import, are dropped on their way, and the chat has to ask by itself.
    let asked = 0
    await page.route(/\/assets\/info-[^/]+\.js$/, (route) => {
      asked += 1
      return asked <= 2 ? route.abort('connectionreset') : route.continue()
    })
    const arrived = page.waitForResponse(/\/assets\/info-[^/]+\.js$/, { timeout: 10_000 })
    await open(page)
    const chat = page.locator('.talk-chat')
    await expect(chat.getByRole('listitem')).toHaveCount(2)
    await expect(chat.locator('[data-slot="info"]')).toHaveCount(0)
    await (await arrived).finished()

    await context.setOffline(true)
    await page.getByRole('textbox', { name: 'Message to Lead' }).fill('Is the build green?')
    await page.getByRole('button', { name: /^Send \(/ }).click()
    const mark = chat.locator('.talk-own-mark').getByRole('button')
    await mark.click()
    await expect(mark).toHaveAttribute('aria-expanded', 'true')
    await expect(page.locator(`[id="${await mark.getAttribute('aria-controls')}"]`)).toContainText('It will be sent when the connection returns.')
  })
})
