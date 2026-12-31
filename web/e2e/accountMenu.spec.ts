import { chromium, expect, test } from '@playwright/test'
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

test('the account menu stays open with Sign out while a retry is loading', async ({ page }) => {
  await page.addInitScript(() => {
    Reflect.deleteProperty(window, 'SpeechRecognition')
    Reflect.deleteProperty(window, 'webkitSpeechRecognition')
  })
  let release: () => void = () => undefined
  const reply = new Promise<void>((resolve) => (release = resolve))
  let refused = true
  await page.route('**/api/me', async (route) => {
    if (refused) return route.fulfill({ status: 422, json: {} })
    await reply
    return route.continue()
  })
  await page.setViewportSize({ width: 1280, height: 800 })
  await page.goto('/desk')
  const account = page.getByRole('button', { name: 'Account', exact: true })
  await account.click()
  const menu = page.getByRole('dialog', { name: 'Account' })
  await expect(menu.getByRole('alert')).toContainText('Could not read the plan limits.')
  refused = false
  try {
    await menu.getByRole('button', { name: 'Load again' }).click()
    await expect(account).toBeVisible()
    await expect(menu).toBeVisible()
    await expect(menu.locator('.account-waiting .skeleton')).toHaveCount(3)
    await expect(menu.getByRole('link', { name: 'Sign out' })).toBeVisible()
  } finally {
    release()
  }
  await expect(page.getByRole('dialog', { name: 'Alice' }).getByRole('heading', { name: 'Personal plan' })).toBeVisible()
})

test('the account menu fits the organization chart on a phone with a scrollbar', async ({ baseURL }, info) => {
  const browser = await chromium.launch({ ...info.project.use.launchOptions, ignoreDefaultArgs: ['--hide-scrollbars'] })
  try {
    const page = await browser.newPage({ ...(baseURL === undefined ? {} : { baseURL }), viewport: { width: 390, height: 844 } })
    const scrollbarCss = 'account-menu-scrollbar-test.css'
    await page.route(`**/${scrollbarCss}`, (route) => route.fulfill({
      contentType: 'text/css',
      body: 'html { overflow-y: scroll; } ::-webkit-scrollbar { width: 10px; }',
    }))
    await page.goto('/org')
    await page.addStyleTag({ url: `/${scrollbarCss}` })
    const face = page.locator('.org-head').getByRole('button', { name: 'Alice', exact: true })
    await expect(face).toBeVisible()
    const widths = () => page.evaluate(() => {
      const { clientWidth, scrollWidth } = document.documentElement
      return { clientWidth, scrollWidth }
    })
    const { clientWidth } = await widths()
    expect(clientWidth).toBeLessThan(390)
    await expect.poll(widths).toEqual({ clientWidth, scrollWidth: clientWidth })

    await face.click()
    const menu = page.getByRole('dialog', { name: 'Alice' })
    await expect(menu.getByRole('link', { name: 'Sign out' })).toBeVisible()
    await expect.poll(widths).toEqual({ clientWidth, scrollWidth: clientWidth })
    await expect.poll(async () => {
      const [popover, anchor] = await Promise.all([menu.boundingBox(), face.boundingBox()])
      return popover !== null && anchor !== null && popover.y >= anchor.y + anchor.height && popover.x + popover.width <= clientWidth
    }).toBe(true)
    await page.keyboard.press('Escape')
    await expect(menu).toBeHidden()
    await expect(face).toBeFocused()
  } finally {
    await browser.close()
  }
})
