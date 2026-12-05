import { mkdirSync } from 'node:fs'
import { expect, test } from '@playwright/test'
import { pageScrollsSideways, resetNode, trackErrors, screenshot } from './helpers'

// The flows a first-time person goes through on a phone, at the width of one.
const DIRECTORY = 'e2e-screenshots'
const PHONE = { width: 390, height: 844 }

test.use({ viewport: PHONE })

let errors: () => string[]

test.beforeAll(() => mkdirSync(DIRECTORY, { recursive: true }))

test.beforeEach(({ page }) => {
  errors = trackErrors(page)
})

test.afterEach(async ({ page }) => {
  expect(await pageScrollsSideways(page)).toBe(false)
  expect(errors()).toEqual([])
})

test('the first screen without a device leads to adding it, and is the list, with the open request a screen of its own', async ({ page, request }) => {
  await resetNode(request)
  await page.goto('/desk')
  const notice = page.locator('.device-notice')
  await expect(notice).toContainText('This device is not added yet. To decide or comment, it has to be added.')
  await expect(notice.getByRole('link', { name: 'Add this device' })).toBeVisible()

  // On a phone the first screen is the list; the open request is a screen of its own.
  await expect(page.locator('.inbox').getByRole('option').first()).toBeVisible()
  await expect(page.getByRole('article')).toBeHidden()

  await notice.getByRole('link', { name: 'Add this device' }).click()
  await expect(page.getByRole('heading', { level: 2, name: 'Browsers and apps that sign' })).toBeVisible()
  await expect(page.locator('.device-notice')).toHaveCount(0)
})

test('opening a request from the list is a screen of its own, with a way back', async ({ page, request }) => {
  await resetNode(request)
  await page.goto('/desk')
  await expect(page.getByRole('article')).toBeHidden()
  await page.getByRole('option', { name: /Which database should the app use in production/ }).click()
  await expect(page.getByRole('article').getByRole('heading', { level: 2 })).toHaveText('Which database should the app use in production?')
  await expect(page.locator('.inbox').getByRole('option').first()).toBeHidden()
  await expect.poll(async () => (await page.getByRole('article').boundingBox())?.y ?? 9999, { timeout: 5000 }).toBeLessThan(400)
  await page.getByRole('button', { name: 'Inbox' }).click()
  await expect(page.getByRole('article')).toBeHidden()
  await expect(page.locator('.inbox').getByRole('option').first()).toBeVisible()
})

test('a person who holds a lot of work stays inside the page, folded and unfolded', async ({ page, request }) => {
  await resetNode(request)
  await page.goto('/people')
  const card = page.locator('article.mate', { hasText: 'Building the checkout flow' })
  await expect(card.locator('.mate-holding .ref')).toHaveCount(6)
  await card.getByRole('button', { name: '+8 more' }).click()
  await expect(card.locator('.mate-holding .ref')).toHaveCount(14)
  await page.getByRole('button', { name: 'Show 7 more' }).click()
  // The afterEach check: nothing makes the page scroll sideways.
})

test('an empty desk says nothing waits, with no blank paper', async ({ page, request }) => {
  await resetNode(request, { empty: true })
  await page.goto('/desk')
  await expect(page.getByText('New ones from your teams appear here.')).toBeVisible()
  await expect(page.getByRole('article')).toHaveCount(0)
  await expect(page.getByRole('heading', { level: 1 })).toHaveText('Inbox')
})

for (const theme of ['light', 'dark'] as const) {
  test(`phone screenshots of the first run in ${theme}`, async ({ page, request }) => {
    await resetNode(request)
    const shoot = (name: string) => screenshot(page, { path: `${DIRECTORY}/phone-${name}-${theme}.png`, fullPage: true, animations: 'disabled' })

    await page.goto(`/desk?theme=${theme}`)
    await expect(page.locator('.device-notice')).toBeVisible()
    await shoot('first-screen')

    await page.locator('.device-notice').getByRole('link', { name: 'Add this device' }).click()
    await expect(page.getByRole('button', { name: 'Add this device' })).toBeVisible()
    await shoot('add-device')

    await page.getByRole('button', { name: 'Add this device' }).click()
    await expect(page.getByText(/Waiting for you to approve this device/)).toBeVisible()
    await shoot('waiting')

    await resetNode(request, { empty: true })
    await page.goto('/desk')
    await expect(page.getByText('New ones from your teams appear here.')).toBeVisible()
    await shoot('empty-desk')
  })
}
