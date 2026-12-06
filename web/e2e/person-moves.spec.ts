import { mkdirSync } from 'node:fs'
import { expect, test, type Page } from '@playwright/test'
import sampleTickets from '../../testdata/client/tickets.json' with { type: 'json' }
import { pageScrollsSideways, resetNode, screenshot, trackErrors } from './helpers'

const DIRECTORY = 'e2e-screenshots'
/** The node's own sample tickets, with every task given to the name `lead`, which the team's view says is the agent `app-lead`. */
const held = {
  ...sampleTickets,
  teams: sampleTickets.teams.map((team) => ({
    ...team,
    epics: team.epics.map((epic) => ({ ...epic, children: epic.children.map((child) => ({ ...child, assignee: 'lead' })) })),
    withoutEpic: team.withoutEpic.map((one) => ({ ...one, assignee: 'lead' })),
  })),
}

/** The sample feed of the team, with a move of a task the agent holds and a move of one it does not. */
async function agentHoldingTasks(page: Page): Promise<void> {
  const at = new Date(Date.now() - 60_000).toISOString()
  await page.route('**/api/orgs/acme/teams/app/activity*', async (route) => {
    const feed = await (await route.fetch()).json()
    const moves = [
      { id: 'move-held', at, kind: 'statusChanged', ref: 'app#13', title: 'Ask for a passkey on the sign-in page', from: 'next', to: 'inProgress' },
      { id: 'move-other', at, kind: 'statusChanged', ref: 'app#999', title: 'A task of someone else', from: 'next', to: 'inProgress' },
    ]
    await route.fulfill({ json: { ...feed, events: [...feed.events, ...moves] } })
  })
  await page.route('**/api/orgs/acme/tickets', (route) => route.fulfill({ json: held }))
  await page.route('**/api/orgs/acme/teams/*/view', async (route) => {
    const view = await (await route.fetch()).json()
    await route.fulfill({ json: { ...view, agentParties: [{ name: 'lead', id: 'app-lead' }] } })
  })
}

const CASES = [
  { locale: 'en', theme: 'light', viewport: { name: 'wide', width: 1440, height: 1000 } },
  { locale: 'ja', theme: 'dark', viewport: { name: 'phone', width: 390, height: 844 } },
] as const

for (const one of CASES) {
  test(`puts the moves of the tasks an agent holds in its recent activity, ${one.locale} at ${one.viewport.name} width in ${one.theme}`, async ({ page, request }) => {
    mkdirSync(DIRECTORY, { recursive: true })
    const errors = trackErrors(page)
    await resetNode(request, { tickets: true, chart: 'sample', activity: true })
    await agentHoldingTasks(page)
    await page.setViewportSize(one.viewport)
    await page.goto(`/org/acme/app?person=app-lead&lang=${one.locale}&theme=${one.theme}`)
    const now = page.locator('.person-now')
    await expect(now.getByText(/Ask for a passkey on the sign-in page/)).toBeVisible()
    await expect(now.getByText(/A task of someone else/)).toHaveCount(0)
    expect(await pageScrollsSideways(page)).toBe(false)
    await now.scrollIntoViewIfNeeded()
    await screenshot(page, { path: `${DIRECTORY}/person-moves-${one.locale}-${one.viewport.name}-${one.theme}.png`, animations: 'disabled' })
    expect(errors()).toEqual([])
  })
}
