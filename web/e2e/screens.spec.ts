import { expect, test } from '@playwright/test'
import { resetNode, trackErrors } from './helpers'
import { withStandInRecognition } from './standInRecognition'

let errors: () => string[]

test.beforeEach(async ({ page, request }) => {
  await resetNode(request)
  errors = trackErrors(page)
})

test.afterEach(() => {
  expect(errors()).toEqual([])
})

test('the organization entry has no menu of pages', async ({ page, request }) => {
  await resetNode(request, { chart: 'sample' })
  await page.goto('/org')
  await expect(page.getByRole('group', { name: 'Tree of units' })).toBeVisible()
  await expect(page.getByRole('navigation', { name: 'Organization pages' })).toHaveCount(0)
})

test('switches the language and keeps it across a reload', async ({ page }) => {
  await withStandInRecognition(page)
  await page.goto('/settings?item=look')
  await page.getByRole('group', { name: 'Language', exact: true }).getByRole('button', { name: '日本語' }).click()
  await expect(page.getByRole('heading', { level: 1 })).toHaveText('設定')
  await page.goto('/desk')
  await expect(page.getByRole('heading', { level: 1 })).toHaveText('インボックス')
  await expect(page.getByRole('region', { name: 'インボックス' }).getByRole('heading', { level: 2, name: /返信が必要/ })).toBeVisible()
  await expect(page.locator('html')).toHaveAttribute('lang', 'ja')
  await page.reload()
  await expect(page.getByRole('heading', { level: 1 })).toHaveText('インボックス')
  await expect(page.getByRole('region', { name: 'インボックス' }).getByRole('heading', { level: 2, name: /返信が必要/ })).toBeVisible()
})

test('follows the theme the viewer picks', async ({ page }) => {
  await withStandInRecognition(page)
  await page.goto('/settings?item=look')
  await page.getByRole('group', { name: 'Theme' }).getByRole('button', { name: 'Dark' }).click()
  await expect(page.locator('html')).toHaveAttribute('data-theme', 'dark')
  const background = await page.evaluate(() => getComputedStyle(document.body).backgroundColor)
  expect(background).toBe('rgb(12, 13, 16)')
})

test('explains a setting behind its ⓘ: a press opens it and the next closes it, and so do Escape and a press outside', async ({ page }) => {
  await withStandInRecognition(page)
  await page.goto('/settings?item=look')
  const mark = page.getByRole('button', { name: 'About the confirmation before sending' })
  const box = page.getByRole('dialog', { name: 'About the confirmation before sending' })
  await mark.click()
  await expect(box).toBeVisible()
  await expect(mark).toHaveAttribute('aria-expanded', 'true')
  await expect(box).toContainText('After you have read a changed explanation, it is asked even when this is off.')
  await mark.click()
  await expect(box).toBeHidden()
  await mark.click()
  await expect(box).toBeVisible()
  await page.keyboard.press('Escape')
  await expect(box).toBeHidden()
  await mark.click()
  await expect(box).toBeVisible()
  await page.getByRole('heading', { level: 2, name: 'Display and input' }).click()
  await expect(box).toBeHidden()
  // None of these presses reached the switch the mark stands beside.
  await expect(page.getByRole('switch', { name: 'Confirm before sending' })).toBeChecked()
})
