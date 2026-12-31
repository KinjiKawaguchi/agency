import { expect, test } from '@playwright/test'
import { resetNode } from './helpers'

const PROPOSAL = 'Add a second frontend agent'
const REQUEST = new RegExp(PROPOSAL)
const unreadDot = (page: import('@playwright/test').Page) => page.locator('.inbox-card').filter({ hasText: PROPOSAL }).locator('.inbox-new-dot')

test('opening a request clears its unread dot after returning to the phone list', async ({ page, request }) => {
  await resetNode(request)
  await page.setViewportSize({ width: 390, height: 844 })
  await page.goto('/desk')
  const row = page.getByRole('option', { name: REQUEST })
  await expect(row.locator('.inbox-new-dot')).toBeVisible()
  await row.click()
  const item = page.getByRole('article')
  await expect(item.getByRole('heading', { name: PROPOSAL })).toBeVisible()
  await expect(unreadDot(page)).toHaveCount(0)
  await item.getByRole('button', { name: 'Inbox' }).click()
  await expect(row).toBeVisible()
  await expect(row.locator('.inbox-new-dot')).toHaveCount(0)
})

test('a request stays read after leaving full view', async ({ page, request }) => {
  await resetNode(request)
  await page.setViewportSize({ width: 1280, height: 900 })
  await page.goto('/desk')
  const row = page.getByRole('option', { name: REQUEST })
  await expect(row.locator('.inbox-new-dot')).toBeVisible()
  await expect(page.getByRole('button', { name: 'One by one' }).locator('svg use')).toHaveAttribute('href', '#i-one-by-one')
  await row.click()
  const item = page.getByRole('article')
  await item.getByRole('button', { name: 'Show this request in full screen' }).click()
  await expect(page.locator('html')).toHaveAttribute('data-whole', 'page')
  await expect(unreadDot(page)).toHaveCount(0)
  await item.getByRole('button', { name: 'Leave full screen' }).click()
  await expect(row).toBeVisible()
  await expect(row.locator('.inbox-new-dot')).toHaveCount(0)
})
