import { expect, test } from '@playwright/test'
import { resetNode, trackErrors } from './helpers'

let errors: () => string[]

test.beforeEach(async ({ page, request }) => {
  await resetNode(request)
  errors = trackErrors(page)
})

test.afterEach(() => {
  expect(errors()).toEqual([])
})

test('costs: subscription windows are projected, and token use says the team does not report it', async ({ page }) => {
  await page.goto('/costs')
  const personal = page.locator('article.fund', { hasText: 'Personal plan' })
  await expect(personal.getByRole('img', { name: /Weekly window: 52% used, about 9\d% at the reset/ })).toBeVisible()
  await expect(personal.getByText('Will run out')).toBeVisible()
  await expect(page.locator('article.fund', { hasText: 'Lab plan' }).getByText('Will go unused')).toBeVisible()
  await expect(page.getByText('This team does not report token usage.')).toHaveCount(2)
})

test('costs: token use by day and by person when the node serves it', async ({ page, request }) => {
  await resetNode(request, { usage: true })
  await page.goto('/costs')
  const columns = page.getByRole('group', { name: 'Cost by day' }).first().locator('.column')
  await expect(columns).toHaveCount(14)
  await page.getByRole('button', { name: '30 days' }).first().click()
  await expect(columns).toHaveCount(30)
  await columns.nth(3).hover()
  await expect(columns.nth(3).locator('.tip')).toBeVisible()
  await expect(page.getByRole('table').first().getByRole('rowheader')).toHaveCount(4)
})

test('switches the language and keeps it across a reload', async ({ page }) => {
  await page.goto('/settings?item=look')
  await page.getByRole('group', { name: 'Language' }).getByRole('button', { name: '日本語' }).click()
  await expect(page.getByRole('heading', { level: 1 })).toHaveText('設定')
  await page.goto('/desk')
  await expect(page.getByRole('heading', { level: 1 })).toHaveText('インボックス')
  await expect(page.getByRole('region', { name: 'インボックス' }).getByRole('heading', { level: 2, name: /判断が必要/ })).toBeVisible()
  await expect(page.locator('html')).toHaveAttribute('lang', 'ja')
  await page.reload()
  await expect(page.getByRole('heading', { level: 1 })).toHaveText('インボックス')
  await expect(page.getByRole('region', { name: 'インボックス' }).getByRole('heading', { level: 2, name: /判断が必要/ })).toBeVisible()
})

test('follows the theme the viewer picks', async ({ page }) => {
  await page.goto('/settings?item=look')
  await page.getByRole('group', { name: 'Theme' }).getByRole('button', { name: 'Dark' }).click()
  await expect(page.locator('html')).toHaveAttribute('data-theme', 'dark')
  const background = await page.evaluate(() => getComputedStyle(document.body).backgroundColor)
  expect(background).toBe('rgb(12, 13, 16)')
})
