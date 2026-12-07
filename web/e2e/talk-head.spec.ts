import { mkdirSync } from 'node:fs'
import { expect, test, type Page } from '@playwright/test'
import { pageScrollsSideways, resetNode, stickingOut, trackErrors, screenshot } from './helpers'

// The head of the list of agents in a real browser: the search, the filter and the two counts share one row on a phone, the field and the choices fit the screen, and
// what is typed narrows the list.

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
    test(`shows the head of the list, its search and its team choices, in ${theme} at ${viewport.name} width`, async ({ page, request }) => {
      await resetNode(request, { chart: 'sample', conversations: true })
      await withAgents(page)
      await page.setViewportSize({ width: viewport.width, height: viewport.height })
      await page.goto(`/talk?theme=${theme}`)
      await expect(page.getByRole('list', { name: 'Agents' })).toBeVisible()
      await expect(page.getByText('8 agents')).toBeAttached()
      // The two icon buttons and the counts are on one row, at the width of a phone too: their centres are within a pixel of each other (rounding each centre
      // instead splits a row whose centres lie either side of a half pixel).
      const row = await page.evaluate(() => [...document.querySelectorAll('.talk-tools > *')].map((one) => one.getBoundingClientRect().top + one.getBoundingClientRect().height / 2))
      expect(row).toHaveLength(3)
      expect(Math.max(...row) - Math.min(...row)).toBeLessThan(1)
      expect(await pageScrollsSideways(page)).toBe(false)
      expect(await stickingOut(page)).toEqual([])
      await screenshot(page, { path: `${DIRECTORY}/talk-head-${theme}-${viewport.name}.png`, fullPage: true, animations: 'disabled' })

      await page.getByRole('button', { name: 'Search' }).click()
      await page.getByRole('searchbox').fill('web')
      await expect(page.getByRole('list', { name: 'Agents' }).getByRole('listitem')).toHaveCount(4)
      await page.getByRole('button', { name: 'Filter' }).click()
      await page.getByRole('group', { name: 'Teams' }).getByRole('button', { name: 'Web' }).click()
      expect(await pageScrollsSideways(page)).toBe(false)
      expect(await stickingOut(page)).toEqual([])
      await screenshot(page, { path: `${DIRECTORY}/talk-head-open-${theme}-${viewport.name}.png`, fullPage: true, animations: 'disabled' })
    })
  }
}

for (const theme of ['light', 'dark'] as const) {
  test(`draws the notice of teams that could not be read as a thin rule at the left, not a box, in ${theme}`, async ({ page, request }) => {
    await resetNode(request, { chart: 'sample', conversations: true })
    await page.goto(`/talk?theme=${theme}`)
    const notice = page.getByRole('status').filter({ hasText: 'could not be read' })
    await expect(notice).toBeVisible()
    // The owner's rule for the screens of this epic: no card. A rule at the left only, as the custody note has, and no rounded corners.
    const style = await notice.evaluate((element) => {
      const computed = getComputedStyle(element)
      return { left: computed.borderLeftWidth, top: computed.borderTopWidth, right: computed.borderRightWidth, bottom: computed.borderBottomWidth, radius: computed.borderTopLeftRadius }
    })
    expect(style).toEqual({ left: '3px', top: '0px', right: '0px', bottom: '0px', radius: '0px' })
  })
}
