import { mkdirSync } from 'node:fs'
import { expect, test, type Locator, type Page } from '@playwright/test'
import { pageScrollsSideways, resetNode, screenshot, stickingOut, trackErrors } from './helpers'

// The background runs of an agent with no plan, as rows of its timeline: what jsdom cannot see. A closed row hides what it holds, its marks and names are read as words,
// and a run that ends goes into the open row without moving the others.

const DIRECTORY = 'e2e-screenshots'
const NOW = Date.parse('2026-11-24T12:00:00Z')
const at = (minutes: number): string => new Date(NOW - minutes * 60_000).toISOString().replace(/\.\d{3}Z$/, 'Z')
const run = (id: string, text: string, begun: number, ended?: number) => ({ id: `s1.${id}`, text, from: at(begun), ...(ended === undefined ? {} : { to: at(ended) }) })
/** 38 that are over, the last three of the same title, and two under way. */
const MANY = [...Array.from({ length: 35 }, (_, index) => run(`r${index}`, `check ${index}`, 900 - index * 20, 890 - index * 20)), ...[150, 130, 110].map((begun) => run(`t${begun}`, 'tests', begun, begun - 5)), run('on-1', 'client build', 90), run('on-2', 'review', 25)]

let errors: () => string[]
let runs: readonly object[]
test.beforeEach(async ({ page, request }) => {
  mkdirSync(DIRECTORY, { recursive: true })
  errors = trackErrors(page)
  runs = MANY
  await resetNode(request, { chart: 'sample', conversations: true, tickets: true, timelines: true })
  await page.route('**/api/orgs/acme/teams/app/view', async (route) => {
    const team = await (await route.fetch()).json()
    await route.fulfill({ json: { ...team, agentParties: [{ name: 'lead', id: 'app-lead' }] } })
  })
  await page.route('**/api/orgs/acme/teams/app/timelines', (route) =>
    route.fulfill({ json: { org: 'acme', team: 'app', generatedAt: at(0), since: at(1440), agents: [{ name: 'lead', steps: [], runs, requests: [], isUnreadable: false }] } }),
  )
})
test.afterEach(async ({ page }) => {
  expect(await pageScrollsSideways(page)).toBe(false)
  expect(errors()).toEqual([])
})

const topOf = async (part: Locator): Promise<number> => {
  const box = await part.boundingBox()
  if (box === null) throw new Error('it is not drawn')
  return box.y
}
const names = (part: Locator): Promise<string[]> => part.getByRole('button').evaluateAll((all) => all.map((one) => one.querySelector('.tl-title')?.textContent ?? ''))

const PLACES = [
  { name: 'the page of the agent', open: async (page: Page) => { await page.goto('/org/acme/app?person=app-lead&lang=en'); return page.locator('.person-body .tl') } },
  {
    name: 'the card on the page of the team',
    open: async (page: Page) => {
      await page.goto('/org/acme/app?lang=en')
      await page.locator('.unit-answers').getByRole('button', { name: 'App lead' }).click()
      return page.getByRole('dialog', { name: 'App lead', exact: true }).locator('.tl')
    },
  },
]

for (const look of [{ name: 'wide', size: { width: 1280, height: 900 }, hasTouch: false }, { name: 'phone', size: { width: 390, height: 844 }, hasTouch: true }]) {
  test.describe(`at ${look.name} width`, () => {
    test.use({ viewport: look.size, hasTouch: look.hasTouch })

    for (const place of PLACES) {
      test(`shows what goes on first and folds what is over, on ${place.name}`, async ({ page }) => {
        const part = await place.open(page)
        const row = part.getByRole('button', { name: 'Ended 38 ended background runs', exact: true })
        await expect(row).toHaveAttribute('aria-expanded', 'false')
        // All that can be reached while it is closed: the two under way, the newest first, and the row.
        await expect(part.getByRole('button')).toHaveCount(3)
        await expect(part.getByRole('button').nth(0)).toHaveAccessibleName('In progress review 25 min')
        await expect(part.getByRole('button').nth(1)).toHaveAccessibleName('In progress client build 1 h 30 min')
        expect(await topOf(part.getByText('No steps'))).toBeLessThan(await topOf(row))
        await expect(row).toBeInViewport()
        await screenshot(page, { path: `${DIRECTORY}/timeline-runs-closed-${place.name.split(' ').at(-1)}-${look.name}.png`, animations: 'disabled' })
        await (look.hasTouch ? row.tap() : row.click())
        await expect(row).toHaveAttribute('aria-expanded', 'true')
        // The three of the same title are one row.
        await expect(part.getByRole('button')).toHaveCount(39)
        await expect(part.getByRole('button').nth(3)).toHaveAccessibleName('Ended tests 3 times 5 min')
        await expect(part.getByRole('button').nth(4)).toHaveAccessibleName('Ended check 34 10 min')
        await expect(part.getByRole('button').last()).toHaveAccessibleName('Ended check 0 10 min')
        await screenshot(page, { path: `${DIRECTORY}/timeline-runs-opened-${place.name.split(' ').at(-1)}-${look.name}.png`, animations: 'disabled' })
      })
    }
  })
}

for (const place of PLACES) {
  test(`holds a title that cannot break, at 320 px, on ${place.name}`, async ({ page }) => {
    const long = 'x'.repeat(70)
    runs = [run('r1', long, 90, 80), run('r2', long, 70, 60), run('on-1', long, 50), run('on-2', long, 40)]
    await page.setViewportSize({ width: 320, height: 800 })
    const part = await place.open(page)
    await part.getByRole('button', { name: /2 ended background runs/ }).click()
    const rows = part.locator('li[data-branches="false"] > .tl-head')
    await expect(rows).toHaveCount(2)
    for (const row of await rows.all()) {
      await expect(row).toContainText('2 times')
      expect(await row.evaluate((node) => node.scrollWidth - node.clientWidth)).toBe(0)
    }
    expect(await part.evaluate((node) => node.scrollWidth - node.clientWidth)).toBe(0)
    expect(await stickingOut(page)).toEqual([])
  })
}

test('is opened and closed with the keyboard, and what it hides is not reached', async ({ page }) => {
  await page.setViewportSize({ width: 1280, height: 900 })
  const part = await (PLACES[0] as (typeof PLACES)[number]).open(page)
  const row = part.getByRole('button', { name: /38 ended background runs/ })
  await part.getByRole('button', { name: /client build/ }).focus()
  await page.keyboard.press('Tab')
  await expect(row).toBeFocused()
  await page.keyboard.press('Tab')
  expect(await part.evaluate((node) => node.contains(document.activeElement))).toBe(false)
  await row.focus()
  await page.keyboard.press('Enter')
  await expect(row).toHaveAttribute('aria-expanded', 'true')
  await expect(part.getByRole('button', { name: /^Ended tests/ })).toBeVisible()
  await page.keyboard.press('Tab')
  await expect(part.getByRole('button', { name: /^Ended tests/ })).toBeFocused()
  await row.focus()
  await page.keyboard.press('Space')
  await expect(row).toHaveAttribute('aria-expanded', 'false')
  await expect(part.getByRole('button')).toHaveCount(3)
})

test('stays open when a run ends, which goes into it without moving those below', async ({ page }) => {
  await page.clock.install()
  await page.setViewportSize({ width: 1280, height: 900 })
  const part = await (PLACES[0] as (typeof PLACES)[number]).open(page)
  await part.getByRole('button', { name: /38 ended background runs/ }).click()
  const below = part.getByRole('button', { name: /^Ended check 34/ })
  await expect.poll(() => part.evaluate((node) => node.getAnimations({ subtree: true }).filter((one) => one instanceof CSSTransition).length)).toBe(0)
  const before = await topOf(below)
  runs = MANY.map((one) => (one.id === 's1.on-1' ? { ...one, to: at(0) } : one))
  await page.clock.runFor(31_000)
  const row = part.getByRole('button', { name: /39 ended background runs/ })
  await expect(row).toHaveAttribute('aria-expanded', 'true')
  expect((await names(part)).slice(0, 5)).toEqual(['review', '39 ended background runs', 'client build', 'tests 3 times', 'check 34'])
  expect(Math.abs((await topOf(below)) - before)).toBeLessThanOrEqual(1)
})
