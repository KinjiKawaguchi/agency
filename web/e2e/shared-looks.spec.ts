import { expect, test, type Locator, type Page } from '@playwright/test'
import { resetNode } from './helpers'

// Looks that several screens share: the tree of a filter, the box to write, a chat that is not there, and the rows under an entry of the main menu.

const styleOf = (line: Locator, ...names: string[]) => line.evaluate((element, wanted) => Object.fromEntries(wanted.map((name) => [name, getComputedStyle(element).getPropertyValue(name)])), names)

/** How a unit's line of the open filter is drawn, how an agent's is, and the branch that leads to one. */
async function treeLook(page: Page, path: string) {
  await page.goto(path)
  await page.getByRole('button', { name: 'Filter', exact: true }).click()
  const lines = page.locator('.narrow-menu:popover-open .pick .pick-row')
  const unit = lines.filter({ has: page.locator(':scope > .icon') }).first()
  const agent = lines.filter({ has: page.locator('.face') }).first()
  await expect(agent).toBeVisible()
  const row = ['font-size', 'font-weight', 'column-gap', 'border-top-left-radius', 'min-height']
  return {
    unit: await styleOf(unit, ...row),
    agent: await styleOf(agent, ...row),
    icon: await styleOf(unit.locator('> .icon'), 'width', 'height'),
    branch: await page.locator('.narrow-menu:popover-open .pick li li').first().evaluate((line) => getComputedStyle(line, '::before').borderBottomLeftRadius),
  }
}

for (const [width, height] of [[1280, '36px'], [390, '44px']] as const) {
  test(`the tree of the filter is drawn the same in the chat and in the inbox at ${width} px: strong names on rounded branches`, async ({ page, request }) => {
    await resetNode(request, { chart: 'sample', conversations: true })
    await page.setViewportSize({ width, height: 900 })
    const line = { 'column-gap': '10px', 'border-top-left-radius': '10px', 'min-height': height }
    const look = {
      unit: { 'font-size': '14px', 'font-weight': '600', ...line },
      agent: { 'font-size': '13px', 'font-weight': '700', ...line },
      icon: { width: '18px', height: '18px' },
      branch: '8px',
    }
    expect(await treeLook(page, '/talk')).toEqual(look)
    expect(await treeLook(page, '/desk')).toEqual(look)
  })
}

test('the box to write shows the focus also while its words are too many, and is red without it', async ({ page, request }) => {
  await resetNode(request, { conversations: true })
  await page.goto('/talk/acme/app/lead')
  const box = page.locator('.talk-dock [data-slot="write-box"]')
  const field = box.getByRole('textbox')
  await field.fill('One line.')
  // The ring of a field that has the focus, once it has come all the way.
  const ring = /^rgb\(.*\) 0px 0px 0px 1px$/
  await expect(box).toHaveCSS('box-shadow', ring)
  const focused = await styleOf(box, 'border-top-color')
  await field.fill('a'.repeat(4_100))
  await expect(field).toHaveAttribute('aria-invalid', 'true')
  await expect(field).toBeFocused()
  await expect(box).toHaveCSS('box-shadow', ring)
  await expect(box).toHaveCSS('border-top-color', focused['border-top-color']!)
  await field.blur()
  await expect(box).toHaveCSS('box-shadow', 'none')
  await expect(box).toHaveCSS('border-top-color', await page.evaluate(() => {
    const probe = document.createElement('i')
    probe.style.color = 'var(--destructive-text)'
    document.body.append(probe)
    const { color } = getComputedStyle(probe)
    probe.remove()
    return color
  }))
})

test('a chat that is not there says so in the colour of what went wrong, tells why at a press, and has a button to the list', async ({ page, request }) => {
  await resetNode(request, { conversations: true })
  await page.goto('/talk/acme/app/nobody')
  const place = page.locator('.not-there')
  const line = place.getByRole('button')
  await expect(line).toHaveCSS('font-weight', '600')
  const color = await line.evaluate((element) => getComputedStyle(element).color)
  expect(color).not.toBe(await page.evaluate(() => getComputedStyle(document.body).color))
  await line.click()
  await expect(page.locator(':popover-open')).toBeVisible()
  await page.keyboard.press('Escape')
  const back = place.getByRole('link')
  await expect(back).toHaveCSS('text-decoration-line', 'none')
  await expect(back).toHaveCSS('border-top-width', '1px')
  await back.click()
  await expect(page).toHaveURL(/\/talk$/)
})

test('a little room stands under the rows of an entry of the menu, and none is left when the menu is folded', async ({ page, request }) => {
  await resetNode(request)
  await page.setViewportSize({ width: 1280, height: 800 })
  await page.goto('/desk')
  const rows = page.getByRole('navigation').getByRole('list', { name: /waiting for you/ })
  await expect(rows).toBeVisible()
  const entry = page.locator('[data-slot="sidebar-menu-item"]').first()
  const roomUnder = () => entry.evaluate((one) => Math.round(one.getBoundingClientRect().bottom - one.querySelector('[data-slot="sidebar-menu-sub"] > li:last-child')!.getBoundingClientRect().bottom))
  await expect.poll(roomUnder).toBe(6)
  await page.getByRole('button', { name: 'Fold the menu' }).click()
  await expect.poll(() => entry.evaluate((one) => Math.round(one.getBoundingClientRect().height - one.querySelector('a')!.getBoundingClientRect().height))).toBe(0)
})

test('the room held for five rows is five rows high, with the little room once, while a team cannot be read', async ({ page, request }) => {
  await resetNode(request)
  await page.setViewportSize({ width: 1280, height: 800 })
  await page.clock.install()
  await page.addInitScript(() => window.localStorage.setItem('agency.menu.lines.desk', '5'))
  await page.route('**/teams/site/view**', (route) => route.fulfill({ status: 503, json: { error: 'down' } }))
  await page.goto('/desk')
  const entry = page.locator('[data-slot="sidebar-menu-item"]').first()
  // The team is asked again for half a minute before it counts as one that cannot be read: the clock runs ahead to there.
  await expect(async () => {
    await page.clock.fastForward(20_000)
    await expect(entry.locator('[data-slot="sidebar-menu-sub"] > li').first()).toBeVisible({ timeout: 500 })
  }).toPass()
  // Under the rows that are there, the room of the ones that did not come.
  await expect(entry.locator('[data-slot="sidebar-menu-sub-room"]')).toBeAttached()
  await expect.poll(() => entry.evaluate((one) => Math.round(one.getBoundingClientRect().height - one.querySelector('a')!.getBoundingClientRect().height))).toBe(5 * 28 + 6)
})
