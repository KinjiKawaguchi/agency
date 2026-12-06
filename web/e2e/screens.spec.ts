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

test('the old costs address opens the Budget tab of the top unit, and the menu has no costs and no evaluation', async ({ page, request }) => {
  await resetNode(request, { chart: 'sample' })
  await page.goto('/costs')
  await expect(page).toHaveURL(/\/org\/[^/?]+\/[^/?]+\?tab=budget$/)
  await expect(page.getByRole('navigation', { name: 'Organization pages' })).toHaveCount(0)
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
