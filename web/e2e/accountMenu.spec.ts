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
