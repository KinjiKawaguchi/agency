import { expect, test, type Locator, type Page } from '@playwright/test'
import { resetNode } from './helpers'

// The service worker would answer for the files it keeps; here the network is what answers.
test.use({ serviceWorkers: 'block' })

/** On the small phone the buttons of the progress do not fit beside the title and stand under it. */
const SIZES = [{ name: 'desktop', width: 1280, height: 900 }, { name: 'phone', width: 390, height: 844 }, { name: 'small phone', width: 320, height: 640 }]

/** The tab of the budget, and the org's progress on its top unit: each is fetched on its own. */
const BUDGET = {
  files: /\/assets\/BudgetTab-[^/]+\.js$/,
  at: '/org/acme/product?tab=budget',
  place: (page: Page) => page.getByRole('region', { name: 'Budget', exact: true }).first(),
  here: (page: Page) => page.locator('.unit-budget'),
}
const PROGRESS = {
  files: /\/assets\/OrgProgress-[^/]+\.js$/,
  at: '/org/acme/product?tab=goal',
  place: (page: Page) => page.getByRole('region', { name: 'Progress', exact: true }),
  here: (page: Page) => page.getByRole('region', { name: 'Progress', exact: true }).getByRole('group', { name: 'Period' }),
}

test.beforeEach(async ({ request }) => {
  await resetNode(request, { chart: 'goals', outcomes: true, evaluation: true })
})

/** Holds files back until told. */
async function holdBack(page: Page, files: RegExp): Promise<() => void> {
  let release = (): void => undefined
  const held = new Promise<void>((resolve) => { release = resolve })
  await page.route(files, async (route) => {
    await held
    await route.continue()
  })
  return release
}

/** Where the parts under the progress stand, once they have stood still for half a second. */
async function placesUnder(page: Page): Promise<string[]> {
  const read = () =>
    page.locator('.unit-frame section').evaluateAll((parts) => {
      const from = parts.findIndex((part) => part.getAttribute('aria-label') === 'Progress')
      return from < 0 ? [] : parts.slice(from).map((part) => `${part.getAttribute('aria-label') ?? ''} ${Math.round(part.getBoundingClientRect().top)}`)
    })
  let last = await read()
  for (let still = 0; still < 5; ) {
    await page.waitForTimeout(100)
    const now = await read()
    still = now.join() === last.join() ? still + 1 : 0
    last = now
  }
  return last
}

for (const [name, part] of [['the budget', BUDGET], ['the progress of the org', PROGRESS]] as const) {
  test(`${name} has the shape of loading in its place until its files are here`, async ({ page }) => {
    const release = await holdBack(page, part.files)
    await page.goto(part.at)
    await expect(part.place(page).locator('.skeleton').first()).toBeVisible()
    await expect(part.place(page).locator('[aria-busy="true"]').first()).toBeVisible()
    await expect(part.here(page)).toHaveCount(0)
    release()
    await expect(part.here(page)).toBeVisible()
  })

  test(`${name} says in its place that its files did not come, and one press brings them`, async ({ page }) => {
    let isLost = true
    await page.route(part.files, (route) => (isLost ? route.abort('internetdisconnected') : route.continue()))
    await page.goto(part.at)
    const notice = part.place(page).getByRole('alert')
    await expect(notice).toContainText('could not be loaded')
    // The rest of the page stands, and nothing says that the node is out of reach.
    await expect(page.getByRole('navigation', { name: 'Product' })).toBeVisible()
    await expect(page.getByText('The node cannot be reached')).toHaveCount(0)
    isLost = false
    await notice.getByRole('button').click()
    await expect(part.here(page)).toBeVisible()
    await expect(notice).toHaveCount(0)
  })
}

for (const { name, ...size } of SIZES) {
  test(`nothing under the progress of the org moves when its files come (${name})`, async ({ page }) => {
    await page.setViewportSize(size)
    // The node's numbers are held back too: what moves when they come is not the files' doing.
    await page.route(/\/api\/orgs\/acme\/progress/, () => undefined)
    const release = await holdBack(page, PROGRESS.files)
    await page.goto(PROGRESS.at)
    await expect(PROGRESS.place(page)).toBeVisible()
    const before = await placesUnder(page)
    release()
    await expect(PROGRESS.here(page)).toBeVisible()
    expect(before.length).toBeGreaterThan(1)
    expect(await placesUnder(page)).toEqual(before)
  })
}

/** How the head of the progress stands: how many lines its title takes, and where its buttons, or the room for them, are. */
function headOf(part: Locator) {
  return part.locator('.part-head').evaluate((head) => {
    const title = head.querySelector('h3')
    const end = head.querySelector('.part-end')
    if (title === null || end === null) throw new Error('the head has no title or no place for its buttons')
    const words = document.createRange()
    words.selectNodeContents(title)
    return {
      lines: new Set([...words.getClientRects()].map((line) => Math.round(line.top))).size,
      buttons: end.getBoundingClientRect().top >= title.getBoundingClientRect().bottom ? 'under' : 'beside',
      isInside: end.getBoundingClientRect().right <= head.getBoundingClientRect().right + 1,
    }
  })
}

// At 390 px the buttons fit beside the title by a few pixels, so that the letters of the machine decide: whichever it is, the stand-in stands as the part does.
test('the title of the progress is whole and its stand-in breaks as the part does where the buttons just fit', async ({ page }) => {
  await page.setViewportSize({ width: 390, height: 800 })
  const release = await holdBack(page, PROGRESS.files)
  await page.goto(`${PROGRESS.at}&lang=en`)
  const part = page.getByRole('region', { name: 'Progress', exact: true })
  await expect(part.locator('[aria-busy="true"]').first()).toBeVisible()
  const standIn = await headOf(part)
  expect(standIn).toMatchObject({ lines: 1, isInside: true })
  release()
  await expect(part.getByRole('group')).toBeVisible()
  expect(await headOf(part)).toEqual(standIn)
})

for (const [width, lang, title, buttons] of [
  [320, 'en', 'Progress', 'under'], [360, 'en', 'Progress', 'under'], [430, 'en', 'Progress', 'beside'], [720, 'en', 'Progress', 'under'], [320, 'ja', '進み', 'beside'],
] as const) {
  test(`the title of the progress is whole and its buttons are ${buttons} it at ${width} px (${lang})`, async ({ page }) => {
    await page.setViewportSize({ width, height: 800 })
    const release = await holdBack(page, PROGRESS.files)
    await page.goto(`${PROGRESS.at}&lang=${lang}`)
    const part = page.getByRole('region', { name: title, exact: true })
    await expect(part.locator('[aria-busy="true"]').first()).toBeVisible()
    const whole = { lines: 1, buttons, isInside: true }
    expect(await headOf(part)).toEqual(whole)
    release()
    await expect(part.getByRole('group')).toBeVisible()
    expect(await headOf(part)).toEqual(whole)
  })
}

/** Where the bars for the days are, under the figures, and how high. */
const daysOf = (part: Locator) =>
  part.locator('.op-days').evaluate((days) => [days.getBoundingClientRect().top - days.closest('.op')!.getBoundingClientRect().top, days.getBoundingClientRect().height].map(Math.round))

/** How the figures of the progress stand: each one's place and the lines of its value, the cost's words in `cost` where they are to be other ones than the node gave. */
function figuresOf(part: Locator, cost?: string) {
  return part.locator('.op-figures').evaluate((grid, words) => {
    const figures = [...grid.querySelectorAll('.op-figure')]
    const last = figures.at(-1)?.querySelector('b')
    if (words !== undefined && last !== null && last !== undefined) last.textContent = words
    const edge = grid.getBoundingClientRect()
    return figures.map((figure) => {
      const value = document.createRange()
      value.selectNodeContents(figure.querySelector('b')!)
      const box = figure.getBoundingClientRect()
      return {
        place: [box.left - edge.left, box.top - edge.top, box.width, box.height].map(Math.round),
        // A line of a value is higher than the small letters in it, which stand a little lower on the same line.
        lines: Math.round(figure.querySelector('b')!.getBoundingClientRect().height / parseFloat(getComputedStyle(figure.querySelector('b')!).lineHeight)),
        isInside: value.getBoundingClientRect().right <= box.right + 1,
      }
    })
  }, cost)
}

for (const [width, rows] of [[320, 2], [390, 2], [720, 2], [1024, 2], [1280, 1]] as const) {
  for (const lang of ['en', 'ja'] as const) {
    test(`each figure of the progress is on one line at ${width} px, and its stand-in stands as it does (${lang})`, async ({ page }) => {
      await page.setViewportSize({ width, height: 900 })
      const release = await holdBack(page, PROGRESS.files)
      await page.goto(`${PROGRESS.at}&lang=${lang}`)
      const part = page.getByRole('region', { name: lang === 'en' ? 'Progress' : '進み', exact: true })
      await expect(part.locator('.op-figures[aria-busy="true"]')).toBeVisible()
      const standIn = await figuresOf(part)
      const days = await daysOf(part)
      expect(new Set(standIn.map(({ place }) => place[1])).size).toBe(rows)
      release()
      await expect(part.getByRole('group')).toBeVisible()
      await expect(part.locator('.op-figure b').last()).toHaveText(/^\$/)
      for (const cost of [undefined, '$12,345']) {
        const figures = await figuresOf(part, cost)
        expect(figures.map(({ place }) => place)).toEqual(standIn.map(({ place }) => place))
        expect(await daysOf(part)).toEqual(days)
        expect(figures.map(({ lines, isInside }) => ({ lines, isInside }))).toEqual(Array.from({ length: 5 }, () => ({ lines: 1, isInside: true })))
      }
      // One that is longer than its place still stays whole.
      expect((await figuresOf(part, '$1,234,567,890')).map(({ lines }) => lines)).toEqual([1, 1, 1, 1, 1])
    })
  }
}
