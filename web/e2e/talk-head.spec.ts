import { mkdirSync } from 'node:fs'
import { expect, test, type Page } from '@playwright/test'
import { pageScrollsSideways, resetNode, stickingOut, trackErrors, screenshot } from './helpers'

// The head of the list of agents in a real browser: the heading and the filter share one row on a phone, the field and the tree fit the screen, and
// what is typed or chosen narrows the list.

const DIRECTORY = 'e2e-screenshots'
const VIEWPORTS = [
  { name: 'desktop', width: 1280, height: 900 },
  { name: 'phone', width: 390, height: 844 },
] as const

let errors: () => string[]
test.beforeEach(({ page }) => {
  mkdirSync(DIRECTORY, { recursive: true })
  errors = trackErrors(page)
})
test.afterEach(() => {
  expect(errors()).toEqual([])
})

const NAMES = ['Lead', 'Backend', 'Frontend', 'Docs', 'Designer', 'Reviewer', 'Release manager', 'An agent with a rather long name that has to wrap or be cut']
const TEAMS = [
  { team: 'app', label: 'App' },
  { team: 'web', label: 'Web' },
]

async function withAgents(page: Page): Promise<void> {
  const agents = NAMES.map((label, index) => {
    const team = TEAMS[index % 2] as (typeof TEAMS)[number]
    return {
      org: 'acme',
      team: team.team,
      teamLabel: team.label,
      talkWith: label.toLowerCase().replace(/[^a-z]+/g, '-').slice(0, 12),
      label,
      state: (['working', 'idle', 'away'] as const)[index % 3],
      isAwaitingReply: index === 1 || index === 4,
      last: { at: new Date(Date.now() - (index + 1) * 3_600_000).toISOString(), kind: 'reply' },
    }
  })
  await page.route('**/api/conversations', (route) => route.fulfill({ json: { agents, unavailable: [] } }))
}

for (const theme of ['light', 'dark'] as const) {
  for (const viewport of VIEWPORTS) {
    test(`shows the head of the list, its search and the tree of its filter, in ${theme} at ${viewport.name} width`, async ({ page, request }) => {
      await resetNode(request, { chart: 'sample', conversations: true })
      await withAgents(page)
      await page.setViewportSize({ width: viewport.width, height: viewport.height })
      await page.goto(`/talk?theme=${theme}`)
      await expect(page.getByRole('list', { name: 'Agents' })).toBeVisible()
      await expect(page.getByRole('list', { name: 'Agents' }).getByRole('listitem')).toHaveCount(8)
      await expect(page.getByText('8 agents')).toHaveCount(0)
      // The heading, the filter and, on a phone, the viewer's face are on one row. Their centres are within a
      // pixel of each other (rounding each centre instead splits a row whose centres lie either side of a half pixel).
      const onTheRow = '.talk-title, .talk-list-head-end > :not([popover])'
      const row = await page.evaluate((selector) => [...document.querySelectorAll(selector)].map((one) => one.getBoundingClientRect().top + one.getBoundingClientRect().height / 2), onTheRow)
      expect(row).toHaveLength(viewport.name === 'phone' ? 3 : 2)
      expect(Math.max(...row) - Math.min(...row)).toBeLessThanOrEqual(1)
      expect(await pageScrollsSideways(page)).toBe(false)
      expect(await stickingOut(page)).toEqual([])
      await screenshot(page, { path: `${DIRECTORY}/talk-head-${theme}-${viewport.name}.png`, fullPage: true, animations: 'disabled' })

      await page.getByRole('searchbox').fill('web')
      await expect(page.getByRole('list', { name: 'Agents' }).getByRole('listitem')).toHaveCount(4)
      await page.getByRole('button', { name: 'Filter' }).click()
      await page.getByRole('checkbox', { name: 'Web', exact: true }).check()
      await expect(page.getByRole('button', { name: 'Remove Web' })).toBeAttached()
      expect(await pageScrollsSideways(page)).toBe(false)
      expect(await stickingOut(page)).toEqual([])
      await screenshot(page, { path: `${DIRECTORY}/talk-head-open-${theme}-${viewport.name}.png`, fullPage: true, animations: 'disabled' })
    })
  }
}

// The tree of a filter is one part that the chat and the inbox share: its search is worked by keyboard in both.
const TREES = [
  { name: 'chat', path: '/talk', field: 'Names and teams' },
  { name: 'inbox', path: '/desk', field: 'Search by name or team' },
] as const

for (const { name, path, field } of TREES) {
  test(`searches the tree of the ${name} filter by keyboard and closes it back to its button`, async ({ page, request }) => {
    await resetNode(request, { chart: 'sample', conversations: true })
    await withAgents(page)
    await page.setViewportSize({ width: 1280, height: 900 })
    await page.goto(path)
    const button = page.getByRole('button', { name: 'Filter', exact: true })
    await button.click()
    const menu = page.locator('.narrow-menu:popover-open')
    const search = menu.getByRole('searchbox', { name: field })
    const boxes = menu.getByRole('checkbox')
    await expect(search).toBeVisible()
    // The inbox has one choice of its own over its search, the chat none: Tab is pressed until the search has the focus.
    for (let presses = 0; presses < 3 && !(await search.evaluate((element) => element === document.activeElement)); presses += 1) await page.keyboard.press('Tab')
    await expect(search).toBeFocused()
    await expect(search).not.toHaveCSS('outline-style', 'none')
    const all = await boxes.count()
    const lines = menu.locator('.pick .pick-row')
    await search.fill('no such name')
    await expect(lines).toHaveCount(0)
    await expect(menu.locator('.pick-none')).toBeVisible()
    await screenshot(page, { path: `${DIRECTORY}/filter-search-${name}.png`, animations: 'disabled' })
    await search.fill('')
    await expect(boxes).toHaveCount(all)
    await page.keyboard.press('Escape')
    await expect(search).toBeHidden()
    await expect(button).toBeFocused()
  })
}

for (const theme of ['light', 'dark'] as const) {
  test(`names the unavailable team and offers to read the list again in ${theme}`, async ({ page, request }) => {
    await resetNode(request, { chart: 'sample', conversations: true })
    let available = false
    const agents = [{ org: 'acme', team: 'app', teamLabel: 'App', talkWith: 'lead', label: 'Lead', isAwaitingReply: false, takesCustody: ['browser'] }]
    await page.route('**/api/conversations', (route) => route.fulfill({ json: { agents, unavailable: available ? [] : [{ org: 'acme', team: 'site' }] } }))
    await page.setViewportSize({ width: 390, height: 844 })
    await page.goto(`/talk?theme=${theme}`)
    const notice = page.getByRole('status').filter({ hasText: 'Could not read agents from Site' })
    await expect(notice).toHaveCSS('border-width', '0px')
    await expect(notice).not.toContainText('acme / site')
    await expect(page.getByRole('link', { name: 'Open the conversation with Lead' })).toBeVisible()
    available = true
    await notice.getByRole('button', { name: 'Read again' }).click()
    await expect(notice).toHaveCount(0)
    await expect(page.getByRole('link', { name: 'Open the conversation with Lead' })).toBeVisible()
  })
}

test('keeps the Japanese heading on one line on a small phone and unread counts in the rows', async ({ page, request }) => {
  await resetNode(request, { chart: 'sample', conversations: true })
  const agents = Array.from({ length: 12 }, (_, index) => ({ org: 'acme', team: 'app', teamLabel: 'App', talkWith: `swe-${index}`, label: `SWE ${index}`, state: 'idle', isAwaitingReply: true, unread: 9 }))
  await page.route('**/api/conversations', (route) => route.fulfill({ json: { agents, unavailable: [] } }))
  await page.addInitScript(() => window.localStorage.setItem('agency.locale', 'ja'))
  await page.setViewportSize({ width: 360, height: 800 })
  await page.goto('/talk')
  await expect(page.locator('.talk-unread')).toHaveCount(12)
  await expect(page.locator('.talk-list-head')).not.toContainText(/返信|12 体/)
  const title = await page.locator('.talk-title').boundingBox()
  expect(title).not.toBeNull()
  expect(title?.height).toBeLessThan(40)
  expect(await pageScrollsSideways(page)).toBe(false)
  expect(await stickingOut(page)).toEqual([])
  await screenshot(page, { path: `${DIRECTORY}/talk-head-small-phone.png`, animations: 'disabled' })
})
