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

async function agentHoldingTasks(page: Page): Promise<void> {
  await page.route('**/api/orgs/acme/tickets', (route) => route.fulfill({ json: held }))
  await page.route('**/api/orgs/acme/teams/*/view', async (route) => {
    const view = await (await route.fetch()).json()
    await route.fulfill({ json: { ...view, agentParties: [{ name: 'lead', id: 'app-lead' }] } })
  })
}

const CASES = [
  { locale: 'en', theme: 'light', viewport: { name: 'wide', width: 1440, height: 1000 }, back: '‹ App lead' },
  { locale: 'ja', theme: 'dark', viewport: { name: 'phone', width: 390, height: 844 }, back: '‹ App lead' },
] as const

for (const one of CASES) {
  test(`opens a task of an agent from its page and goes back to the page, ${one.locale} at ${one.viewport.name} width in ${one.theme}`, async ({ page, request }) => {
    mkdirSync(DIRECTORY, { recursive: true })
    const errors = trackErrors(page)
    await resetNode(request, { tickets: true, chart: 'sample', activity: true })
    await agentHoldingTasks(page)
    await page.setViewportSize(one.viewport)
    await page.goto(`/org/acme/app?person=app-lead&lang=${one.locale}&theme=${one.theme}`)
    const section = page.locator('.person-held')
    const task = section.locator('.person-held-task').first()
    await expect(task).toBeVisible()
    expect(await pageScrollsSideways(page)).toBe(false)
    await section.scrollIntoViewIfNeeded()
    await screenshot(page, { path: `${DIRECTORY}/person-held-${one.locale}-${one.viewport.name}-${one.theme}.png`, animations: 'disabled' })
    await task.click()
    const back = page.getByRole('button', { name: one.back })
    await expect(back).toBeVisible()
    expect(await pageScrollsSideways(page)).toBe(false)
    await screenshot(page, { path: `${DIRECTORY}/person-held-task-${one.locale}-${one.viewport.name}-${one.theme}.png`, animations: 'disabled' })
    await back.click()
    await expect(page).toHaveURL(/person=app-lead/)
    await expect(section).toBeVisible()
    expect(errors()).toEqual([])
  })
}
