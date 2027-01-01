import { expect, test, type Locator, type Page } from '@playwright/test'
import { budgetChart, teamBudget } from '../src/test/unitBudget'
import { enrolBrowser, pageScrollsSideways, resetNode, trackErrors } from './helpers'

const PHONE = { width: 390, height: 844 } as const
const WIDE = { width: 1280, height: 900 } as const

let errors: () => string[]

test.beforeEach(({ page }) => {
  errors = trackErrors(page)
})

test.afterEach(() => {
  expect(errors()).toEqual([])
})

async function boxOf(one: Locator) {
  const box = await one.boundingBox()
  if (box === null) throw new Error('it is not drawn')
  return box
}

/** The boxes of two parts at the same moment, once what came in has come to rest: a picker takes its parts with it while it grows, so two reads one after the other are of two places. */
async function boxesAtOnce(page: Page, ...parts: [Locator, Locator]) {
  const nodes = await Promise.all(parts.map((one) => one.elementHandle()))
  await expect.poll(() => page.evaluate(() => document.getAnimations().filter((one) => one.playState === 'running' && one.effect?.getTiming().iterations !== Infinity).length)).toBe(0)
  const [first, second] = await page.evaluate((all) => all.map((one) => one!.getBoundingClientRect().toJSON() as DOMRect), nodes)
  return [first!, second!] as const
}

/** What a colour of the theme is where it is used. */
const themeColor = (page: Page, name: string) =>
  page.evaluate((variable) => {
    const probe = document.body.appendChild(document.createElement('i'))
    probe.style.color = `var(${variable})`
    const color = getComputedStyle(probe).color
    probe.remove()
    return color
  }, name)

test('has the gear right after the name of the team, however short that is', async ({ page, request }) => {
  await resetNode(request, { chart: 'sample' })
  await enrolBrowser(page, request)
  for (const viewport of [WIDE, PHONE]) {
    await page.setViewportSize(viewport)
    await page.goto('/org/acme/app?lang=en')
    const gear = page.getByRole('button', { name: 'Settings of App', exact: true })
    await expect(gear).toBeVisible()
    await page.evaluate(() => document.fonts.ready)
    const end = await page.locator('.unit-title').evaluate((title) => Math.max(...Array.from(title.querySelectorAll('h2, .place-line'), (line) => {
      const range = document.createRange()
      range.selectNodeContents(line)
      return range.getBoundingClientRect().right
    })))
    expect((await boxOf(gear)).x - end).toBeLessThanOrEqual(20)
    expect(await pageScrollsSideways(page)).toBe(false)
  }
})

test('says that nothing was found in line with the words of the search', async ({ page, request }) => {
  await resetNode(request, { chart: 'sample' })
  await page.setViewportSize(PHONE)
  await page.goto('/org?lang=en')
  const field = page.getByRole('searchbox', { name: 'Search units and participants' })
  await field.fill('zzzz')
  const said = page.locator('.unit-found')
  await expect(said).toHaveText('Nothing found')
  const [above, below] = await boxesAtOnce(page, field, said)
  expect(below.y - (above.y + above.height)).toBeGreaterThanOrEqual(24)
  expect(below.x - above.x).toBe(12)
})

test('offers what can be added in plain weight, and marks a name that is taken', async ({ page, request }) => {
  await resetNode(request, { chart: 'sample' })
  await enrolBrowser(page, request)
  await page.setViewportSize(WIDE)
  await page.goto('/org?lang=en')
  await page.getByRole('button', { name: 'Change the organization' }).click()
  expect((await boxOf(page.getByRole('button', { name: 'Move App lead', exact: true }))).width).toBe(20)
  await page.getByRole('button', { name: 'Add to Development', exact: true }).click()
  const menu = page.locator('.chart-menu')
  await expect(menu.getByRole('button', { name: 'Subteam' })).toHaveCSS('font-weight', '400')
  await menu.getByRole('button', { name: 'Subteam' }).click()
  await menu.getByLabel('Team name').fill('App')
  await expect(menu.getByRole('alert').locator('svg')).toBeVisible()
  await page.keyboard.press('Escape')
  await page.getByRole('button', { name: 'Add to Development', exact: true }).click()
  await menu.getByRole('button', { name: 'Member', exact: true }).click()
  const [about, name] = await boxesAtOnce(page, menu.getByRole('button', { name: /^About/ }), menu.getByRole('textbox'))
  expect(about.y + about.height).toBeLessThanOrEqual(name.y)
})

test('leads a line from each team to what is in it where a lead is chosen', async ({ page, request }) => {
  await resetNode(request, { chart: 'sample' })
  await enrolBrowser(page, request)
  await page.setViewportSize(PHONE)
  await page.goto('/org/acme/app?lang=en')
  await page.getByRole('button', { name: 'Settings of App', exact: true }).click()
  await page.locator('.team-settings').getByRole('button', { name: 'Lead', exact: true }).click()
  const picker = page.getByRole('dialog', { name: 'Lead', exact: true })
  const field = picker.getByRole('searchbox')
  const [mark, box] = await boxesAtOnce(page, picker.locator('.team-seek > .icon'), field)
  expect(mark.x).toBeGreaterThan(box.x)
  expect(mark.y + mark.height / 2).toBeCloseTo(box.y + box.height / 2, 0)
  const inside = picker.locator('.team-picker-tree li li').first()
  await expect(inside).toHaveCSS('padding-left', '24px')
  expect(await inside.evaluate((line) => getComputedStyle(line, '::before').borderLeftWidth)).toBe('1px')
  expect(await pageScrollsSideways(page)).toBe(false)
})

test('has the name of the target over its line, also where the line is at the top', async ({ page, request }) => {
  await resetNode(request, { chart: 'goals', outcomes: true })
  await enrolBrowser(page, request)
  await page.setViewportSize(PHONE)
  await page.goto('/org/acme/product?tab=goal&lang=en')
  const card = page.getByRole('article', { name: 'Activation' })
  const name = card.getByText('Target 50%', { exact: true })
  await expect(name).toBeVisible()
  const [words, line] = await boxesAtOnce(page, name, card.locator('.kpi-trend-target'))
  expect(words.y + words.height).toBeLessThanOrEqual(line.y + 1)
  await expect(card).toHaveCSS('padding-left', '20px')
  const column = await boxOf(card.locator('.kpi-trend-ticks'))
  for (const tick of await card.locator('.kpi-trend-ticks span').all()) expect((await boxOf(tick)).x).toBeGreaterThanOrEqual(column.x)
  expect(column.width).toBeLessThanOrEqual(60)
})

test('has the budget beside what was spent in the colour of second words', async ({ page, request }) => {
  await resetNode(request, { chart: 'sample' })
  await page.route('**/api/about', async (route) => {
    const about = await (await route.fetch()).json()
    await route.fulfill({ json: { ...about, capabilities: [...about.capabilities, 'budget', 'unitBudgets'] } })
  })
  await page.route('**/api/orgs/acme/chart', (route) => route.fulfill({ json: budgetChart }))
  await page.route('**/api/orgs/acme/teams/*/budget', (route) => route.fulfill({ json: teamBudget(10) }))
  await page.route('**/api/orgs/acme/budget', (route) => route.fulfill({ json: {
    org: 'acme', weekStart: '2026-11-30', generatedAt: '2026-12-03T00:00:00Z', total: { spentUsd: 10 },
    units: budgetChart.units.map(({ id }) => ({ unit: id, spentUsd: 10, capUsd: 40, state: 'ok' })),
  } }))
  await page.goto('/org/acme/design?tab=budget&lang=en')
  const second = await themeColor(page, '--ink-2')
  await expect(page.locator('.budget-sum > .muted')).toHaveCount(2)
  for (const words of await page.locator('.budget-sum > .muted').all()) await expect(words).toHaveCSS('color', second)
})

test('has the search of the history close to its filters', async ({ page, request }) => {
  await resetNode(request, { chart: 'sample', history: 4 })
  await enrolBrowser(page, request)
  await page.setViewportSize(PHONE)
  await page.goto('/org?page=history&lang=en')
  const filters = page.locator('.find-filters')
  await expect(filters).toBeVisible()
  // Both are measured in one moment: the page still moves into its place as they are first drawn.
  const between = await page.evaluate(() => {
    const [field, below] = ['.find-box > input', '.find-filters'].map((part) => document.querySelector(part)?.getBoundingClientRect())
    return field === undefined || below === undefined ? undefined : below.top - field.bottom
  })
  expect(between).toBeCloseTo(8, 2)
})
