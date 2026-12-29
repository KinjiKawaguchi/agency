import { expect, test } from '@playwright/test'
import { resetNode } from './helpers'

test.beforeEach(async ({ request }) => {
  await resetNode(request)
})

for (const { name, state } of [
  { name: 'open', state: 'open' },
  { name: 'folded', state: 'folded' },
] as const) {
  test(`the person's name opens their menu over it, and the browser closes it, with the main menu ${name}`, async ({ page }) => {
    await page.addInitScript((kept) => localStorage.setItem('agency.menu', kept), state)
    await page.setViewportSize({ width: 1280, height: 800 })
    await page.goto('/desk')
    const person = page.getByRole('button', { name: 'Alice', exact: true })
    const menu = page.getByRole('dialog', { name: 'Alice' })
    await expect(menu).toBeHidden()

    await person.click()
    await expect(menu).toBeVisible()
    await expect(menu.getByRole('link', { name: 'Sign out' })).toBeVisible()
    // It stands over the name, whole on the screen, and does not cover it.
    await expect
      .poll(async () => {
        const [over, under] = [await menu.boundingBox(), await person.boundingBox()]
        return over !== null && under !== null && over.y >= 0 && over.x >= 0 && over.width > 300 && over.y + over.height <= under.y
      })
      .toBe(true)

    await page.keyboard.press('Escape')
    await expect(menu).toBeHidden()
    await expect(person).toBeFocused()

    await person.click()
    await expect(menu).toBeVisible()
    await person.click()
    await expect(menu).toBeHidden()

    await person.click()
    await expect(menu).toBeVisible()
    await page.mouse.click(1000, 400)
    await expect(menu).toBeHidden()
  })
}

test("the person's face at the head of the settings opens the same menu under it on a phone", async ({ page }) => {
  await page.setViewportSize({ width: 390, height: 844 })
  await page.goto('/settings')
  const face = page.getByRole('button', { name: 'Alice', exact: true })
  const menu = page.getByRole('dialog', { name: 'Alice' })
  await face.click()
  const period = menu.getByText('5 hours', { exact: true }).first()
  await expect(period).toBeVisible()
  const alignment = await menu.locator('.account-when:visible').evaluateAll((lines) => lines.map((line) => {
    const row = line.getBoundingClientRect()
    const reset = line.lastElementChild!.getBoundingClientRect()
    const forecast = line.querySelector('.account-short')?.getBoundingClientRect()
    return Math.abs(row.right - reset.right) < 1 && (!forecast || (Math.abs(row.left - forecast.left) < 1 && forecast.top === reset.top))
  }))
  expect(alignment).toContain(true)
  expect(alignment).not.toContain(false)
  expect(await period.evaluate((label) => {
    const range = document.createRange()
    range.selectNodeContents(label)
    return range.getClientRects().length
  })).toBe(1)
  await expect(menu.getByRole('link', { name: 'Sign out' })).toBeVisible()
  await expect
    .poll(async () => {
      const [list, over] = [await menu.boundingBox(), await face.boundingBox()]
      return list !== null && over !== null && list.y >= over.y + over.height && list.x >= 0 && list.x + list.width <= 390
    })
    .toBe(true)
  await page.keyboard.press('Escape')
  await expect(menu).toBeHidden()
  await expect(face).toBeFocused()
})
