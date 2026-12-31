import { expect, test } from '@playwright/test'
import { enrolBrowser, openDecide, PROPOSAL_AT, resetNode, trackErrors } from './helpers'

// Putting the open request off: the menu with its times stands whole in the window, and the card that says until when stands over the request, which can still be answered.
let errors: () => string[]

test.beforeEach(async ({ page, request }) => {
  await resetNode(request, { requestHolds: true })
  errors = trackErrors(page)
  await enrolBrowser(page, request)
  await page.emulateMedia({ reducedMotion: 'reduce' })
})
test.afterEach(() => {
  expect(errors()).toEqual([])
})

for (const [name, size] of [['a wide window', { width: 1280, height: 800 }], ['a phone', { width: 390, height: 780 }]] as const) {
  test(`puts the open request off and takes it back in ${name}`, async ({ page }) => {
    await page.setViewportSize(size)
    await page.goto(PROPOSAL_AT)
    const button = page.getByRole('button', { name: 'Put off', exact: true })
    await button.click()
    const menu = page.getByRole('dialog', { name: 'When it comes back' })
    await expect(menu.getByRole('button')).toHaveCount(await page.evaluate(() => new Date().getDay() === 0 ? 4 : 5))
    const [at, box] = [await button.boundingBox(), await menu.boundingBox()]
    if (at === null || box === null) throw new Error('The menu or its button is not drawn.')
    expect(box.y).toBeGreaterThanOrEqual(at.y + at.height)
    expect(box.x).toBeGreaterThanOrEqual(0)
    expect(box.x + box.width).toBeLessThanOrEqual(size.width)
    expect(await menu.evaluate((one) => one.scrollWidth <= one.clientWidth)).toBe(true)

    await menu.getByRole('button', { name: /^Tomorrow morning/ }).click()
    const card = page.getByRole('status').filter({ hasText: 'Put off until tomorrow' })
    await expect(card).toBeInViewport({ ratio: 1 })
    await expect(menu).toBeHidden()
    await expect(button).toHaveCount(0)
    expect(await page.evaluate(() => document.documentElement.scrollWidth <= window.innerWidth)).toBe(true)
    await openDecide(page)
    await page.keyboard.press('Escape')

    await card.getByRole('button', { name: 'Take it back now' }).click()
    await expect(card).toHaveCount(0)
    await expect(button).toBeVisible()
  })
}

test('opens by the keys, and closes without putting anything off', async ({ page }) => {
  await page.goto(PROPOSAL_AT)
  const button = page.getByRole('button', { name: 'Put off', exact: true })
  await button.focus()
  await page.keyboard.press('Enter')
  const menu = page.getByRole('dialog', { name: 'When it comes back' })
  await expect(menu.getByRole('button', { name: 'No time' })).toBeVisible()
  await page.keyboard.press('Escape')
  await expect(menu).toBeHidden()
  await expect(button).toBeFocused()
})

test('puts a request off from its row without opening the request', async ({ page }) => {
  await page.goto('/desk')
  const title = 'Drop support for the old export format?'
  const row = page.getByRole('option').filter({ hasText: title })
  const clock = page.getByRole('button', { name: `Put off ${title}` })
  const age = row.locator('.inbox-when')
  await expect(clock).toHaveCSS('opacity', '0')
  await expect(age).toBeVisible()
  await row.focus()
  await page.keyboard.press('Tab')
  await expect(clock).toBeFocused()
  await expect(clock).toHaveCSS('opacity', '1')
  await expect(age).toBeHidden()
  await page.keyboard.press('Shift+Tab')
  await expect(age).toBeVisible()
  await row.hover()
  await expect(age).toBeHidden()
  await clock.click()
  await page.getByRole('button', { name: 'No time' }).click()
  const held = page.getByRole('button', { name: /^On hold/ })
  await expect(held).toHaveAttribute('aria-expanded', 'false')
  await expect(row).toHaveCount(0)
  await held.click()
  await expect(row).toBeVisible()
  await expect(page).not.toHaveURL(/item=/)
})
