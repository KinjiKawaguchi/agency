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
