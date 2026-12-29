import { expect, test } from '@playwright/test'
import { resetNode } from './helpers'

test.beforeEach(async ({ request }) => {
  await resetNode(request)
})

test('the menu starts folded where the window is narrow, follows its width until the person chooses, and then keeps what they chose', async ({ page }) => {
  const fold = page.getByRole('button', { name: 'Fold the menu' })
  const open = page.getByRole('button', { name: 'Open the menu' })
  for (const [width, button] of [
    [720, open],
    [999, open],
    [1000, fold],
    [1280, fold],
  ] as const) {
    await page.setViewportSize({ width, height: 800 })
    await page.goto('/desk')
    await expect(button, `${width} px wide`).toBeVisible()
  }
  await page.setViewportSize({ width: 800, height: 800 })
  await expect(open).toBeVisible()

  await open.click()
  await expect(fold).toBeVisible()
  await page.reload()
  await expect(fold).toBeVisible()

  await fold.click()
  await page.setViewportSize({ width: 1280, height: 800 })
  await expect(open).toBeVisible()
  await page.reload()
  await expect(open).toBeVisible()
})
