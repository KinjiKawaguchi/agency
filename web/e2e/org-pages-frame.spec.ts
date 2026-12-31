import { expect, test, type Page } from '@playwright/test'
import { enrolBrowser, pageScrollsSideways, resetNode, stickingOut, trackErrors } from './helpers'

const executablePath = process.env.AGENCY_CHROMIUM_PATH
// The scrollbars are drawn and take room, as on a computer with a mouse: only then does a page that grows past the window show whether it moves. The worker has its own tests (pwa.spec.ts).
test.use({ launchOptions: { ...(executablePath === undefined ? {} : { executablePath }), ignoreDefaultArgs: ['--hide-scrollbars'] }, serviceWorkers: 'block' })

const SIZES = [
  { name: 'desktop', width: 1280, height: 900, gutter: 24 },
  { name: 'phone', width: 390, height: 844, gutter: 16 },
] as const
/** Each page, and what is there once all of it has been read. */
const PAGES: ReadonlyArray<readonly [id: string, whole: (page: Page) => Promise<void>]> = [
  ['members', (page) => expect(page.getByRole('button', { name: /^Carol/ })).toBeVisible()],
  ['approvals', (page) => expect(page.getByText('3f2a-9c01-77be')).toBeVisible()],
  ['history', (page) => expect(page.getByText(/^#\d+$/).last()).toHaveText('#1')],
  ['plugins', (page) => expect(page.getByRole('region', { name: 'Plugins of this node' }).getByRole('switch')).toHaveCount(3)],
  ['recoveryKey', (page) => expect(page.getByRole('region', { name: 'Recovery key of Acme' })).toBeVisible()],
]

let errors: () => string[]

test.beforeEach(({ page }) => {
  errors = trackErrors(page)
})

test.afterEach(() => {
  expect(errors()).toEqual([])
})

/** Writes down, frame by frame, each place the heading of the open page and its icon stand in, from the first frame they are there. */
const watchHeading = (page: Page): Promise<unknown> =>
  page.addInitScript(() => {
    const places: string[] = []
    Object.assign(window, { headingPlaces: places })
    const look = (): void => {
      const parts = [...document.querySelectorAll('.open-page > header, .open-page > header > h2 svg:first-of-type')].slice(0, 2)
      const place = parts.map((part) => part.getBoundingClientRect()).map((box) => [box.left, box.top, box.width, box.height].map(Math.round).join(' ')).join(', ')
      if (place !== '' && places.at(-1) !== place) places.push(place)
      requestAnimationFrame(look)
    }
    requestAnimationFrame(look)
  })

/** The same for the menu, which on a phone is the bar at the foot of the screen. */
const watchBar = (page: Page): Promise<unknown> =>
  page.addInitScript(() => {
    const places: string[] = []
    Object.assign(window, { barPlaces: places })
    const look = (): void => {
      const box = document.querySelector('[data-slot="sidebar"]')?.getBoundingClientRect()
      const place = box === undefined ? '' : [box.left, box.top, box.width, box.height].map(Math.round).join(' ')
      if (place !== '' && places.at(-1) !== place) places.push(place)
      requestAnimationFrame(look)
    }
    requestAnimationFrame(look)
  })

test('the bar at the foot stands in one place, whichever page opens over it and however long that page grows', async ({ page, request }) => {
  await resetNode(request, { chart: 'sample', members: true, history: 230 })
  await page.setViewportSize({ width: 390, height: 844 })
  await page.emulateMedia({ reducedMotion: 'reduce' })
  await enrolBrowser(page, request)
  await watchBar(page)
  const seen: string[] = []
  for (const [address, isThere] of [
    ['/', () => expect(page.getByRole('region', { name: 'Inbox' })).toBeVisible()],
    ['/org', () => expect(page.getByRole('group', { name: 'Tree of units' })).toBeVisible()],
    ['/org?page=members', () => expect(page.getByRole('button', { name: /^Carol/ })).toBeVisible()],
    ['/org?page=history', () => expect(page.getByText(/^#\d+$/).last()).toHaveText('#1')],
  ] as const) {
    await page.goto(address)
    await isThere()
    const places = await page.evaluate(() => (window as unknown as { barPlaces: string[] }).barPlaces)
    expect(places, address).toHaveLength(1)
    seen.push(...places)
  }
  expect(new Set(seen).size).toBe(1)
})

for (const { name, gutter, ...size } of SIZES) {
  for (const [id, whole] of PAGES) {
    test(`the page ${id} stands in the middle and does not move while it is read, at ${name} width`, async ({ page, request }) => {
      await resetNode(request, { members: true, claims: 'waiting', history: 230, plugins: 'sample', unitPanels: 'sample', orgAttachments: 'sample' })
      await page.setViewportSize(size)
      await page.emulateMedia({ reducedMotion: 'reduce' })
      // Without it the notice that asks to add this device comes over the page once the node has answered.
      await enrolBrowser(page, request)
      await watchHeading(page)
      await page.goto(`/org?page=${id}`)
      await whole(page)
      expect(await stickingOut(page)).toEqual([])
      expect(await pageScrollsSideways(page)).toBe(false)
      expect(await page.evaluate(() => (window as unknown as { headingPlaces: string[] }).headingPlaces)).toHaveLength(1)

      const [main, column] = [await page.getByRole('main').boundingBox(), await page.locator('.org-page').boundingBox()]
      if (main === null || column === null) throw new Error('the page is not there')
      expect(column.width).toBeCloseTo(Math.min(720, main.width - 2 * gutter), 0)
      expect(column.x - main.x).toBeCloseTo((main.width - column.width) / 2, 0)
    })
  }

  // The menu shows the pages on a wide screen until it is folded: then the name is the way from one to the other, as it is on a phone.
  test(`the name stays at its height from a page to the chart and back, at ${name} width`, async ({ page, request }) => {
    await resetNode(request, { chart: 'sample', members: true, history: 3, plugins: 'sample' })
    await page.setViewportSize(size)
    await page.emulateMedia({ reducedMotion: 'reduce' })
    await page.addInitScript(() => localStorage.setItem('agency.menu', 'folded'))
    await enrolBrowser(page, request)
    const nameOfPage = page.locator('.org-page-name')
    const middle = async (): Promise<number> => {
      const box = await nameOfPage.boundingBox()
      if (box === null) throw new Error('the page has no name')
      return box.y + box.height / 2
    }
    const go = async (title: string): Promise<void> => {
      await nameOfPage.click()
      await page.locator('#org-pages-list').getByRole('link', { name: title }).click()
      await expect(nameOfPage.locator('.org-page-word')).toHaveText(title)
    }
    await page.goto('/org?page=members')
    await expect(nameOfPage.locator('.org-page-word')).toHaveText('Members')
    const height = await middle()
    await go('Org chart')
    await expect(page.getByRole('group', { name: 'Tree of units' })).toBeVisible()
    expect(await middle()).toBeCloseTo(height, 0)
    await go('Plugins')
    expect(await middle()).toBeCloseTo(height, 0)
  })

  test(`a page and the name over the chart keep clear of a notice, at ${name} width`, async ({ page, request }) => {
    await resetNode(request, { chart: 'sample', members: true })
    await page.setViewportSize(size)
    await page.emulateMedia({ reducedMotion: 'reduce' })
    await page.addInitScript(() => localStorage.setItem('agency.menu', 'folded'))
    for (const [address, first] of [['/org?page=members', '.org-page'], ['/org', '.org-head']] as const) {
      await page.goto(address)
      await expect(page.locator('.device-notice')).toBeVisible()
      await expect(page.locator(first)).toBeVisible()
      const [notice, below] = [await page.locator('.device-notice').boundingBox(), await page.locator(first).boundingBox()]
      if (notice === null || below === null) throw new Error('the page is not there')
      expect(below.y - (notice.y + notice.height)).toBeCloseTo(12, 0)
    }
  })
}
