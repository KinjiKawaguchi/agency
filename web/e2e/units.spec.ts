import { expect, test, type Page } from '@playwright/test'
import { enrolBrowser, pageScrollsSideways, resetNode, screenshot } from './helpers'

// The org screen's tree of units: the layout that jsdom cannot see. A branch 14 levels deep, then the shallower rows after it, and enough rows after those to scroll the deep branch up under the stack.

const unit = (id: string, parent?: string) => ({ id, label: `Unit ${id}`, ...(parent === undefined ? {} : { parent }), holds: { people: 0, agents: 0 } })
const DEEP = {
  org: 'acme',
  label: 'Acme',
  version: 1,
  shape: 2,
  units: [unit('u0'), ...Array.from({ length: 13 }, (_, index) => unit(`u${index + 1}`, `u${index}`)), unit('b', 'u0'), unit('c'), ...Array.from({ length: 12 }, (_, index) => unit(`z${index}`))],
  members: [],
}

test('rounds the corners of the chart placeholders while its read is pending', async ({ page, request }) => {
  await resetNode(request, { chart: 'sample' })
  let release: () => void = () => undefined
  const chart = new Promise<void>((resolve) => { release = resolve })
  await page.route('**/api/orgs/acme/chart', async (route) => {
    await chart
    await route.continue()
  })
  const faces = page.locator('.units-wait > .skeleton.box')
  try {
    await page.goto('/org/acme')
    await expect(faces).toHaveCount(7)
    await expect(faces.first()).toHaveCSS('width', '28px')
    await expect(faces.first()).toHaveCSS('height', '28px')
    await expect(faces.first()).toHaveCSS('border-radius', '28%')
  } finally {
    release()
  }
  await expect(page.getByRole('group', { name: 'Tree of units' })).toBeVisible()
  await expect(faces).toHaveCount(0)
})

async function openDeepTree(page: Page, request: Parameters<typeof resetNode>[0]): Promise<void> {
  await resetNode(request, { chart: 'sample' })
  await page.route(/\/api\/orgs\/[^/]+\/chart$/, (route) => route.fulfill({ json: DEEP }))
  await page.setViewportSize({ width: 390, height: 800 })
  await page.goto('/org')
  await expect(page.getByRole('group', { name: 'Tree of units' })).toBeVisible()
}

/** Scrolls so that the row of `id` is `below` pixels under the top of the frame: clear of the stack, which is at most a hundred pixels. */
const scrollToRow = (page: Page, id: string, below = 0) =>
  page.locator('.unit-tree').evaluate(
    (tree, [unitId, offset]) => {
      const row = tree.querySelector<HTMLElement>(`[data-unit="${unitId}"]`) as HTMLElement
      tree.scrollTop += row.getBoundingClientRect().top - tree.getBoundingClientRect().top - Number(offset)
    },
    [id, below] as const,
  )

/** Waits for the slide of the tree to end: a box measured during it is not where it will stay. */
const settled = (page: Page) => page.locator('.unit-canvas').evaluate((canvas) => Promise.all(canvas.getAnimations().map((animation) => animation.finished)))

const shiftOf = (page: Page) => page.locator('.unit-canvas').evaluate((canvas) => Number.parseFloat(canvas.style.getPropertyValue('--shift')))

test('a row shallower than the one being read stays on screen, at the left edge', async ({ page, request }) => {
  await openDeepTree(page, request)
  await scrollToRow(page, 'u13', 100)
  await expect.poll(() => shiftOf(page)).toBeGreaterThanOrEqual(160)
  await settled(page)
  const frame = (await page.locator('.unit-tree').boundingBox())!
  for (const id of ['b', 'c']) {
    const button = (await page.locator(`[data-unit="${id}"] .unit-node`).boundingBox())!
    expect(button.x).toBeGreaterThanOrEqual(frame.x - 1)
    expect(button.x + button.width).toBeLessThanOrEqual(frame.x + frame.width + 1)
  }
  expect(await pageScrollsSideways(page)).toBe(false)
})

test('a unit chosen from the stack on top comes to rest below the stack, not behind it', async ({ page, request }) => {
  await openDeepTree(page, request)
  await scrollToRow(page, 'u13', 100)
  const more = page.getByRole('button', { name: /more levels up/ })
  // "… 9 more levels up" goes to the nearest of the nine, the tenth unit of the way down: u8.
  const hidden = Number.parseInt((await more.textContent())!.replace(/\D+/g, ' ').trim(), 10)
  await more.click()
  await expect(async () => {
    await settled(page)
    const stack = (await page.locator('.unit-stack').boundingBox())!
    const target = (await page.locator(`[data-unit="u${hidden - 1}"] .unit-node`).boundingBox())!
    expect(target.y).toBeGreaterThanOrEqual(stack.y + stack.height - 1)
  }).toPass()
})

for (const [name, width] of [['wide', 1280], ['narrow', 390]] as const) {
  test(`a row of a person or agent in the tree says who answers for a unit, and stays in the tree, ${name}`, async ({ page, request }) => {
    await resetNode(request, { chart: 'sample' })
    await page.setViewportSize({ width, height: 900 })
    await page.goto('/org')
    await expect(page.getByRole('group', { name: 'Tree of units' })).toBeVisible()
    await expect(page.locator('[data-person]').first()).toBeVisible()
    expect(await page.locator('[data-person]').count()).toBeGreaterThan(3)
    await expect(page.locator('[data-person="app-lead"] .unit-badge')).toHaveText('Head')
    await expect(page.locator('[data-unit="web"][data-person="dev-lead"] .unit-badge')).toHaveText('Also')
    expect(await pageScrollsSideways(page)).toBe(false)
  })
}

test('draws the vacant seat icon and a state only on an agent identified by the team', async ({ page, request }) => {
  await resetNode(request, { chart: 'sample', timelines: true })
  await page.goto('/org/acme')
  const glyph = page.locator('.unit-seat > .seat-circle .icon').first()
  await expect(glyph).toBeVisible()
  await expect(glyph).toHaveCSS('width', '18px')
  await expect(glyph.locator('use')).toHaveAttribute('href', '#i-person')
  await expect(page.locator('[data-person="app-lead"] .unit-face .state-mark')).toBeVisible()
  await expect(page.locator('.unit-seat .state-mark')).toHaveCount(0)
})

test.describe('the tree’s chat link', () => {
  test.use({ serviceWorkers: 'block' })

  test('draws the chat link while the conversation words are held back', async ({ page, request }) => {
    await resetNode(request, { chart: 'sample', conversations: true })
    const agent = { org: 'acme', team: 'app', teamLabel: 'App', talkWith: 'lead', label: 'App lead', isAwaitingReply: false, orgAgent: 'app-lead' }
    await page.route('**/api/conversations', (route) => route.fulfill({ json: { agents: [agent], unavailable: [] } }))
    const bundle = /\/assets\/talk-[\w-]+\.js$/
    // The conversation API has a file with the same prefix. Only the catalogue defines these words.
    const isWords = (script: string) => /\bkeptState\s*:/.test(script)
    let release = (): void => undefined
    const held = new Promise<void>((resolve) => (release = resolve))
    await page.route(bundle, async (route) => {
      const response = await route.fetch()
      if (isWords(await response.text())) await held
      await route.fulfill({ response })
    })
    try {
      await page.goto('/org/acme?lang=en', { waitUntil: 'commit' })
      const link = page.getByRole('link', { name: 'Talk to App lead' })
      await expect(link).toBeVisible()
      const words = page.waitForResponse(async (response) => bundle.test(response.url()) && response.ok() && isWords(await response.text()))
      await Promise.all([words, link.focus().then(release)])
      await expect(link).toBeFocused()
      await expect(link).toHaveAttribute('href', /\/talk\/acme\/app\/lead/)
    } finally {
      release()
    }
  })
})

test('the tree takes the whole window and gives it back at Escape, and keeps its place while the page has it', async ({ page, request }) => {
  await resetNode(request, { chart: 'sample' })
  await page.setViewportSize({ width: 1280, height: 420 })
  await page.goto('/org/acme/dev')
  const tree = page.locator('.unit-tree')
  const menu = page.locator('[data-slot="sidebar"]')
  await expect(tree).toBeVisible()
  await tree.evaluate((node) => node.scrollTo({ top: 60 }))
  const place = await tree.evaluate((node) => node.scrollTop)
  expect(place).toBeGreaterThan(0)

  await page.getByRole('button', { name: 'Show this page in full screen' }).click()
  await expect(menu).toBeHidden()
  await expect(tree).toBeHidden()
  await page.keyboard.press('Escape')
  await expect(menu).toBeVisible()
  await expect(tree).toBeVisible()
  expect(await tree.evaluate((node) => node.scrollTop)).toBe(place)

  await page.getByRole('button', { name: 'Show the org chart in full screen' }).click()
  await expect(menu).toBeHidden()
  await expect(page.locator('.units-detail')).toBeHidden()
  expect(await pageScrollsSideways(page)).toBe(false)
  // What is opened from the tree is seen: the tree gives the window back.
  await page.locator('[data-person="carol"] .unit-person-name').click()
  await expect(page.getByRole('heading', { level: 2, name: 'Carol' })).toBeVisible()
  await expect(menu).toBeVisible()
})

test('Escape gives the window back while the talk window is docked beside the page, and the talk window takes only its own', async ({ page, request }) => {
  await resetNode(request, { chart: 'sample', conversations: true })
  await enrolBrowser(page, request)
  await page.addInitScript(() => window.localStorage.setItem('agency.talk.window.alice', JSON.stringify({ layout: 'docked', presence: 'open', place: { org: 'acme', team: 'app', talkWith: 'lead' }, position: null })))
  await page.setViewportSize({ width: 1280, height: 800 })
  await page.goto('/org/acme/app')
  const talk = page.locator('.tw-window.is-docked')
  const menu = page.locator('[data-slot="sidebar"]')
  await expect(talk).toBeVisible()
  await page.getByRole('button', { name: 'Show this page in full screen' }).click()
  await expect(menu).toBeHidden()
  await page.keyboard.press('Escape')
  await expect(menu).toBeVisible()
  await expect(talk).toBeVisible()

  await page.getByRole('button', { name: 'Show this page in full screen' }).click()
  await expect(menu).toBeHidden()
  await talk.focus()
  await page.keyboard.press('Escape')
  await expect(talk).toHaveCount(0)
  await expect(menu).toBeHidden()
})

test('the name of the home node stays over what has the whole window', async ({ page, request }) => {
  await resetNode(request, { chart: 'sample', homeNodes: true })
  await page.setViewportSize({ width: 1280, height: 800 })
  await page.goto('/org/acme/app')
  const node = page.locator('.node-chip')
  await expect(node).toBeVisible()
  for (const [name, shown] of [['Show this page in full screen', '.unit-head'], ['Show the org chart in full screen', '.unit-tree']] as const) {
    await page.getByRole('button', { name }).click()
    await expect(page.locator('[data-slot="sidebar"]')).toBeHidden()
    await expect(node).toBeInViewport({ ratio: 1 })
    await expect(async () => {
      const above = (await node.boundingBox())!
      const below = (await page.locator(shown).boundingBox())!
      expect(below.y).toBeGreaterThanOrEqual(above.y + above.height)
      expect(below.y).toBeLessThan(800)
    }).toPass()
    // The tree scrolls by itself: the window does not, which would carry the name out of sight.
    if (shown === '.unit-tree') expect(await page.evaluate(() => document.documentElement.scrollHeight - window.innerHeight)).toBeLessThanOrEqual(0)
    await page.getByRole('button', { name: 'Leave full screen' }).click()
    await expect(page.locator('[data-slot="sidebar"]')).toBeVisible()
  }
})

test('Escape closes the place of the line before it gives the window back', async ({ page, request }) => {
  await resetNode(request, { chart: 'sample' })
  await page.setViewportSize({ width: 1280, height: 800 })
  await page.goto('/org/acme/app')
  await page.getByRole('button', { name: 'Show this page in full screen' }).click()
  await expect(page.locator('[data-slot="sidebar"]')).toBeHidden()
  await page.locator('.unit-head .place-line').hover()
  const place = page.getByRole('dialog', { name: 'Where App is in the org' })
  await expect(place).toBeVisible()
  await page.keyboard.press('Escape')
  await expect(place).toBeHidden()
  await expect(page.locator('[data-slot="sidebar"]')).toBeHidden()
  await page.keyboard.press('Escape')
  await expect(page.locator('[data-slot="sidebar"]')).toBeVisible()
})

test('the line that names a place shows it in the org, and Escape closes it', async ({ page, request }) => {
  await resetNode(request, { chart: 'sample' })
  await page.setViewportSize({ width: 1280, height: 800 })
  await page.goto('/org/acme/app')
  await page.locator('.unit-head .place-line').hover()
  const place = page.getByRole('dialog', { name: 'Where App is in the org' })
  await expect(place.getByRole('listitem')).toHaveText(['Acme', 'Product', 'Development', 'App'])
  await page.keyboard.press('Escape')
  await expect(place).toBeHidden()
})

/** The names on the place line that are cut, and whether the marks between them are all seen. */
const placeLine = (page: Page) =>
  page.locator('.unit-head .place-line').evaluate((line) => ({
    cut: [...line.querySelectorAll('.place-name, .place-end')].filter((name) => name.scrollWidth > name.clientWidth).map((name) => name.textContent),
    marks: [...line.querySelectorAll('.place-mark')].filter((mark) => mark.getBoundingClientRect().width > 0).length,
  }))

for (const [what, path] of [['a unit', '/org/acme/app'], ['a seat', '/org/acme/app?seat=frank']] as const) {
  test(`on a phone the line under the name of ${what} is cut where the bar has no room, and names the whole way when it is pressed`, async ({ page, request }) => {
    await resetNode(request, { chart: 'sample' })
    await page.setViewportSize({ width: 390, height: 844 })
    await page.goto(path)
    await expect(page.locator('.unit-head .place-line')).toBeVisible()
    await page.evaluate(() => document.fonts.ready)
    expect(await page.locator('.unit-head .place-end').evaluate((name) => name.scrollWidth <= name.clientWidth)).toBe(true)
    expect(await pageScrollsSideways(page)).toBe(false)
    await page.locator('.unit-head .place-line').click()
    await expect(page.getByRole('dialog', { name: /^Where / }).getByRole('listitem').first()).toHaveText('Acme')
  })
}

for (const size of [{ width: 1280, height: 800 }]) {
  for (const [what, path] of [['a unit', '/org/acme/app'], ['a seat', '/org/acme/app?seat=frank']] as const) {
    test(`the line under the name of ${what} has the units above it in full, with the marks between them, at ${size.width} px`, async ({ page, request }) => {
      await resetNode(request, { chart: 'sample' })
      await page.setViewportSize(size)
      await page.goto(path)
      await expect(page.locator('.unit-head .place-line')).toBeVisible()
      await page.evaluate(() => document.fonts.ready)
      const { cut, marks } = await placeLine(page)
      expect(cut).toEqual([])
      expect(marks).toBeGreaterThan(0)
      expect(await pageScrollsSideways(page)).toBe(false)
    })
  }
}

test('where the row has no room the names above are cut and the marks between them stay', async ({ page, request }) => {
  await resetNode(request, { chart: 'sample' })
  const long = (id: string, parent?: string) => ({ ...unit(id, parent), label: `A unit with a rather long name ${id}` })
  await page.route(/\/api\/orgs\/[^/]+\/chart$/, (route) => route.fulfill({ json: { ...DEEP, units: [long('a'), long('b', 'a'), long('c', 'b')] } }))
  await page.setViewportSize({ width: 390, height: 844 })
  await page.goto('/org/acme/c')
  await expect(page.locator('.unit-head .place-line')).toBeVisible()
  const { cut, marks } = await placeLine(page)
  expect(cut).toContain('A unit with a rather long name a')
  expect(marks).toBe(1)
})

test.describe('the settings of a unit', () => {
  // The script of the gear is held by its address, which a service worker would answer for.
  test.use({ serviceWorkers: 'block' })

  test('come beside the unit’s name without moving a tab, at 390 px', async ({ page, request }) => {
    await resetNode(request, { chart: 'sample' })
    // The owner, on a node that takes a change of who writes to a team's agents: the viewer who has a gear.
    await page.route('**/api/about', async (route) => {
      const about = (await (await route.fetch()).json()) as { capabilities: string[] }
      await route.fulfill({ json: { ...about, capabilities: [...about.capabilities, 'talkCustodyChanges'] } })
    })
    await page.route('**/api/me', async (route) => {
      const me = (await (await route.fetch()).json()) as { orgs: Array<{ id: string }> }
      await route.fulfill({ json: { ...me, orgs: me.orgs.map((org) => (org.id === 'acme' ? { ...org, isRoot: true } : org)) } })
    })
    let release = () => {}
    const held = new Promise<void>((resolve) => {
      release = resolve
    })
    await page.route(/\/assets\/UnitSettings-[^/]*\.js$/, async (route) => {
      await held
      await route.continue()
    })
    await page.setViewportSize({ width: 390, height: 844 })
    await page.goto('/org/acme/app')
    const tabs = page.getByRole('navigation', { name: 'Pages of App' })
    await expect(tabs).toBeVisible()
    await page.evaluate(() => document.fonts.ready)
    const before = (await tabs.boundingBox())!
    release()
    await expect(page.getByRole('button', { name: 'Settings of App' })).toBeVisible()
    expect((await tabs.boundingBox())!.y).toBeCloseTo(before.y, 0)
    expect(await pageScrollsSideways(page)).toBe(false)
    await screenshot(page, { path: 'e2e-screenshots/unit-settings-gear-phone.png', animations: 'disabled' })
  })
})
