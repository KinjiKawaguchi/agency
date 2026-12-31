import { expect, test, type Page } from '@playwright/test'
import { resetNode, trackErrors } from './helpers'

// The room at the edge of the window: of the line about a browser that is not registered, on every page, and of the last button in the head of what is open.
const VIEWPORTS = [
  { name: 'wide', size: { width: 1280, height: 900 }, room: 24, head: 16 },
  { name: 'phone', size: { width: 390, height: 844 }, room: 16, head: 12 },
] as const
const PAGES = [
  ['the inbox', '/desk', '.desk'],
  ['the organization', '/org', '.org-head'],
  ['the members', '/org?page=members', '.org-page'],
  ['the list of conversations', '/talk', '.talk-list-pane'],
  ['a conversation', '/talk/acme/app/lead', '.talk-head'],
  ['a conversation that is not there', '/talk/acme/app/nobody', '.not-there'],
  ['an unknown address', '/no/such/page', '.not-there'],
] as const
const REQUEST = '/desk?item=acme:app:r-20261124-110000-a1b2'

let errors: () => string[]

test.beforeEach(async ({ page, request }) => {
  await resetNode(request, { chart: 'sample', conversations: true, members: true, metrics: 'usual' })
  errors = trackErrors(page)
})

/** How far the last element of a selector stands from the two edges of the page. */
const roomOf = (page: Page, selector: string): Promise<{ left: number; right: number }> =>
  page.locator(`${selector}:visible`).last().evaluate((one) => {
    const [own, main] = [one.getBoundingClientRect(), document.querySelector('main')!.getBoundingClientRect()]
    return { left: Math.round(own.left - main.left), right: Math.round(main.right - own.right) }
  })

for (const { name, size, room, head } of VIEWPORTS) {
  for (const [what, address, drawn] of PAGES) {
    test(`the line has the same room at both sides on ${what}, ${name}`, async ({ page }) => {
      await page.setViewportSize(size)
      await page.goto(address)
      await expect(page.locator(drawn).first()).toBeVisible()
      await expect(page.locator('.device-notice')).toBeVisible()
      expect(await roomOf(page, '.device-notice')).toEqual({ left: room, right: room })
      // A conversation that is not there is a refused read, which the browser logs.
      if (address !== '/talk/acme/app/nobody') expect(errors()).toEqual([])
    })
  }

  test(`the line starts with the column of the speeds and has the same room at both sides, ${name}`, async ({ page }) => {
    await page.setViewportSize(size)
    await page.goto('/latency')
    await expect(page.locator('.latency')).toBeVisible()
    await expect(page.locator('.device-notice')).toBeVisible()
    // That page has a wider room of its own, and its column ends before the line does.
    const line = await roomOf(page, '.device-notice')
    expect(line.left).toBe((await roomOf(page, '.latency')).left)
    expect(line.right).toBe(line.left)
  })

  test(`the head of a conversation ends as that of a request does, ${name}`, async ({ page }) => {
    await page.setViewportSize(size)
    await page.goto(REQUEST)
    await expect(page.locator('.request-head-act button').last()).toBeVisible()
    expect((await roomOf(page, '.request-head-act button')).right).toBe(head)
    await page.goto('/talk/acme/app/lead')
    await expect(page.locator('.talk-head')).toBeVisible()
    const buttons = await page.locator('.talk-head > .icon-button:visible, .talk-whole:visible').evaluateAll((all) => all.map((one) => one.getBoundingClientRect()).map(({ left, right }) => ({ left, right })).sort((one, other) => one.left - other.left))
    expect(buttons).toHaveLength(name === 'wide' ? 2 : 1)
    expect((await page.locator('main').evaluate((main) => main.getBoundingClientRect().right)) - buttons.at(-1)!.right).toBeCloseTo(head, 0)
    if (name === 'wide') expect(buttons[1]!.left - buttons[0]!.right).toBeCloseTo(8, 0)
  })
}
