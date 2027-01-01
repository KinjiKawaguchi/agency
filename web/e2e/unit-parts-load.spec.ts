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
