import { expect, test, type Page } from '@playwright/test'
import { pageScrollsSideways, resetNode } from './helpers'

// The head of the inbox: the way to go one by one at the end of the heading, the search under it, then the kinds with the two menus at the end of their row.

test.use({ serviceWorkers: 'block', colorScheme: 'light' })

const CONTROLS = '**/assets/InboxControls-*.js'
const NOTHING = 'rgba(0, 0, 0, 0)'
const PROPOSAL = 'Add a second frontend agent'

const head = (page: Page) => page.locator('.inbox-head')
const start = (page: Page) => head(page).getByRole('button', { name: /^(One by one|1件ずつ対応する)$/ })
const search = (page: Page) => page.locator('.inbox').getByRole('searchbox')
const kinds = (page: Page) => page.locator('.inbox-kinds').getByRole('button')
const menus = (page: Page) => page.locator('.inbox-tools > button')
const boxOf = async (one: ReturnType<Page['locator']>) => (await one.boundingBox())!
const groundOf = (one: ReturnType<Page['locator']>) => one.evaluate((element) => getComputedStyle(element).backgroundColor)

async function open(page: Page, path = '/desk'): Promise<void> {
  await page.emulateMedia({ reducedMotion: 'reduce' })
  await page.goto(path)
  await expect(search(page)).toBeVisible()
}

/** The names of what the Tab key reaches from the heading on, up to the first request. */
async function stops(page: Page): Promise<Array<{ name: string; x: number; y: number; bottom: number }>> {
  const reached = []
  await page.locator('.inbox-head h1').click()
  for (let presses = 0; presses < 12; presses += 1) {
    await page.keyboard.press('Tab')
    const stop = await page.evaluate(() => {
      const one = document.activeElement as HTMLElement
      const { x, y, bottom } = one.getBoundingClientRect()
      return { isRow: one.getAttribute('role') === 'option', name: one.getAttribute('aria-label') ?? one.textContent ?? '', x, y, bottom }
    })
    if (stop.isRow) return reached
    reached.push({ name: stop.name, x: stop.x, y: stop.y, bottom: stop.bottom })
  }
  throw new Error('no request was reached')
}

for (const [name, viewport, hasTouch] of [['a wide window', { width: 1280, height: 800 }, false], ['a phone', { width: 390, height: 844 }, true]] as const) {
  test.describe(`on ${name}`, () => {
    test.use({ viewport, hasTouch })

    test('has one filled button, at the end of the heading, and the two menus at the end of the row of the kinds', async ({ page, request }) => {
      await resetNode(request)
      await open(page)
      const [title, begin, field, first, last, filter, sort] = await Promise.all([page.locator('.inbox-head h1 .icon'), start(page), search(page), kinds(page).first(), kinds(page).last(), menus(page).first(), menus(page).last()].map(boxOf))
      const middle = (box: typeof begin) => box!.y + box!.height / 2
      expect(Math.abs(middle(title) - middle(begin))).toBeLessThanOrEqual(1)
      expect(begin!.y + begin!.height).toBeLessThanOrEqual(field!.y)
      expect(field!.y + field!.height).toBeLessThanOrEqual(first!.y)
      for (const one of [last, filter, sort]) expect(Math.abs(middle(one) - middle(first))).toBeLessThanOrEqual(1)
      expect(last!.x + last!.width).toBeLessThan(filter!.x)
      // The button and the last menu end at the same edge.
      expect(Math.abs(begin!.x + begin!.width - (sort!.x + sort!.width))).toBeLessThanOrEqual(1)

      const ink = await page.evaluate(() => {
        const probe = document.body.appendChild(document.createElement('i'))
        probe.style.color = 'var(--ink)'
        const color = getComputedStyle(probe).color
        probe.remove()
        return color
      })
      expect(await groundOf(start(page))).toBe(ink)
      const grounds = await Promise.all([kinds(page).nth(0), kinds(page).nth(1), kinds(page).nth(2), menus(page).first(), menus(page).last()].map(groundOf))
      expect(grounds.slice(1)).toEqual([NOTHING, NOTHING, NOTHING, NOTHING])
      expect(grounds[0]).toMatch(/ 0\.11\)$/)
    })

    test('is reached by the keyboard in the order it is seen', async ({ page, request }) => {
      await resetNode(request)
      await open(page)
      const reached = await stops(page)
      expect(reached.map((one) => one.name)).toEqual(['One by one', 'Search requests', 'All', 'Filter', 'Sort'])
      for (const [index, one] of reached.slice(1).entries()) {
        const before = reached[index]!
        expect(one.y >= before.bottom || one.x > before.x, `${one.name} stands after ${before.name}`).toBe(true)
      }
      // The arrows go through the kinds.
      await kinds(page).first().focus()
      await page.keyboard.press('ArrowRight')
      await expect(page.getByRole('button', { name: 'Needs a reply' })).toBeFocused()
    })

    test('keeps the height of the heading while one request, or none, waits', async ({ page, request }) => {
      await resetNode(request)
      await open(page)
      await expect(start(page)).toBeVisible()
      const [heading, field] = [await boxOf(head(page)), await boxOf(search(page))]
      await search(page).fill(PROPOSAL)
      await expect(page.locator('.inbox-rows').getByRole('option')).toHaveCount(1)
      await expect(start(page)).toHaveCount(0)
      expect(await boxOf(head(page))).toEqual(heading)
      expect(await boxOf(search(page))).toEqual(field)

      await resetNode(request, { empty: true })
      await open(page)
      await expect(page.locator('.inbox-nothing')).toBeVisible()
      await expect(start(page)).toHaveCount(0)
      expect((await boxOf(head(page))).height).toBe(heading.height)
    })

    test('has the same head while its controls are fetched', async ({ page, request }) => {
      await resetNode(request)
      let letThrough = (): void => undefined
      const held = new Promise<void>((resolve) => (letThrough = resolve))
      await page.route(CONTROLS, async (route) => {
        await held
        await route.continue()
      })
      await page.goto('/desk')
      await expect(page.locator('.inbox').getByRole('option').first()).toBeVisible()
      await expect(page.locator('.device-notice')).toBeVisible()
      const places = async () => {
        const all = await page.locator('.inbox-head, .inbox-head h1 .icon, .inbox-search, .inbox-kinds > *, .inbox-tools > button').all()
        return Promise.all(all.map(async (one) => ({ ...(await boxOf(one)), ground: await groundOf(one) })))
      }
      await page.evaluate(() => document.fonts.ready)
      const before = await places()
      expect(before).toHaveLength(8)
      letThrough()
      await expect(search(page)).toBeVisible()
      await expect(start(page)).toBeVisible()
      const after = await places()
      expect(after.map((one) => one.ground)).toEqual(before.map((one) => one.ground))
      for (const [index, one] of after.entries()) for (const edge of ['x', 'y', 'width', 'height'] as const) expect(Math.abs(one[edge] - before[index]![edge]), `${edge} of part ${index}`).toBeLessThanOrEqual(1)
    })
  })
}

test.describe('with a finger', () => {
  test.use({ viewport: { width: 390, height: 844 }, hasTouch: true })

  test('its targets are large enough, and each does what it says', async ({ page, request }) => {
    await resetNode(request)
    await open(page)
    for (const one of [start(page), ...(await kinds(page).all())]) expect((await boxOf(one)).height).toBeGreaterThanOrEqual(44)
    for (const one of await menus(page).all()) expect(Math.min((await boxOf(one)).width, (await boxOf(one)).height)).toBeGreaterThanOrEqual(36)
    await kinds(page).nth(1).tap()
    await expect(kinds(page).nth(1)).toHaveAttribute('aria-pressed', 'true')
    await expect(kinds(page).nth(0)).toHaveAttribute('aria-pressed', 'false')
    expect(await groundOf(kinds(page).nth(0))).toBe(NOTHING)
    await kinds(page).nth(0).tap()
    await menus(page).first().tap()
    await page.getByRole('checkbox', { name: 'Also show what waits for another member' }).tap()
    await page.keyboard.press('Escape')
    const filter = page.getByRole('button', { name: 'Filter (1)' })
    // Its sign stands on the button.
    expect(await filter.evaluate((element) => getComputedStyle(element, '::after').width)).toBe('7px')
    await start(page).tap()
    await expect(page.getByRole('dialog', { name: 'One by one' })).toBeVisible()
  })
})

for (const lang of ['en', 'ja']) {
  test(`holds one line on the narrowest phone, in ${lang}`, async ({ page, request }) => {
    await resetNode(request)
    await page.setViewportSize({ width: 320, height: 640 })
    await open(page, `/desk?lang=${lang}`)
    expect((await boxOf(head(page))).height).toBe(44)
    const [title, begin, last, filter] = await Promise.all([page.locator('.inbox-head h1'), start(page), menus(page).last(), menus(page).first()].map(boxOf))
    expect(title!.x + title!.width).toBeLessThanOrEqual(begin!.x)
    expect(await page.locator('.inbox-head h1').evaluate((element) => element.scrollWidth <= element.clientWidth)).toBe(true)
    expect(last!.x + last!.width).toBeLessThanOrEqual(320 - 16 + 1)
    const row = await boxOf(page.locator('.inbox-kinds'))
    expect(row.x + row.width).toBeLessThanOrEqual(filter!.x)
    expect(await pageScrollsSideways(page)).toBe(false)
  })

  test(`holds one line in a list beside an open request, in ${lang}`, async ({ page, request }) => {
    await resetNode(request)
    await page.setViewportSize({ width: 1280, height: 800 })
    await open(page, `/desk?lang=${lang}`)
    const { height } = await boxOf(head(page))
    await page.locator('.inbox').getByRole('option').first().click()
    await expect(page.getByRole('article')).toBeVisible()
    await expect.poll(async () => (await boxOf(page.locator('.desk-pile'))).width).toBeLessThan(300)
    expect((await boxOf(head(page))).height).toBe(height)
    const [title, begin, list] = await Promise.all([page.locator('.inbox-head h1'), start(page), page.locator('.desk-pile')].map(boxOf))
    expect(title!.x + title!.width).toBeLessThanOrEqual(begin!.x)
    expect(begin!.x + begin!.width).toBeLessThan(list!.x + list!.width)
    expect(await page.locator('.desk-pile').evaluate((element) => element.scrollWidth <= element.clientWidth)).toBe(true)
    expect(await page.locator('.inbox-head h1').evaluate((element) => element.scrollWidth <= element.clientWidth)).toBe(true)
    // As narrow as the list can be left, the name is cut at its end and the button stays whole.
    await page.evaluate(() => window.localStorage.setItem('agency.sidebar.inbox', JSON.stringify({ hidden: false, width: 180 })))
    await page.reload()
    await expect(start(page)).toBeVisible()
    await expect.poll(async () => (await boxOf(page.locator('.desk-pile'))).width).toBeLessThan(200)
    expect((await boxOf(head(page))).height).toBe(height)
    const [narrow, whole] = [await boxOf(page.locator('.desk-pile')), await boxOf(start(page))]
    expect(whole.x + whole.width).toBeLessThan(narrow.x + narrow.width)
    // The picture of the heading and the start of its name are seen.
    expect((await boxOf(page.locator('.inbox-head h1'))).width).toBeGreaterThan(60)
  })
}
