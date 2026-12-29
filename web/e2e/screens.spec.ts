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

test('the organization opens at its chart, whose row under the entry is the open one', async ({ page, request }) => {
  await resetNode(request, { chart: 'sample' })
  await page.goto('/org')
  await expect(page.getByRole('group', { name: 'Tree of units' })).toBeVisible()
  await expect(page.getByRole('link', { name: 'Org chart' })).toHaveAttribute('aria-current', 'page')
})

for (const [name, width] of [['folded', 1280], ['on a phone', 390]] as const) {
  test(`the name of an organization page opens the other pages under it, with the menu ${name}`, async ({ page, request }) => {
    await resetNode(request, { chart: 'sample', members: true, history: 3 })
    await page.addInitScript(() => localStorage.setItem('agency.menu', 'folded'))
    await page.setViewportSize({ width, height: 844 })
    await page.goto('/org?page=members')
    const button = page.getByRole('button', { name: 'Members', exact: true })
    const pages = page.getByRole('dialog', { name: 'Pages of the organization' })
    await expect(button).toHaveAttribute('aria-expanded', 'false')
    await button.click()
    await expect(pages).toBeVisible()
    await expect(button).toHaveAttribute('aria-expanded', 'true')
    await expect
      .poll(async () => {
        const [list, over] = [await pages.boundingBox(), await button.boundingBox()]
        return list !== null && over !== null && list.y >= over.y + over.height && list.x >= 0 && list.x + list.width <= width
      })
      .toBe(true)
    await button.click()
    await expect(pages).toBeHidden()
    await button.click()
    await pages.getByRole('link', { name: 'History' }).click()
    await expect(page).toHaveURL(/\/org\?page=history$/)
    await expect(page.getByRole('button', { name: 'History', exact: true })).toBeVisible()
    await expect(pages).toBeHidden()
  })
}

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
