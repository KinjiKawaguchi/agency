import { mkdirSync } from 'node:fs'
import { expect, test, type Page } from '@playwright/test'
import { budgetChart, sameFunding, teamBudget } from '../src/test/unitBudget'
import { pageScrollsSideways, resetNode, trackErrors, screenshot } from './helpers'

const DIRECTORY = 'e2e-screenshots'
const CASES = [
  { locale: 'ja', theme: 'light', viewport: { name: 'wide', width: 1440, height: 1000 }, says: '調査ノード の 調査チームの契約 と同じ' },
  { locale: 'en', theme: 'dark', viewport: { name: 'phone', width: 390, height: 844 }, says: 'Same as 調査チームの契約 on 調査ノード' },
  { locale: 'en', theme: 'light', viewport: { name: 'wide', width: 1440, height: 1000 }, says: 'Same as 調査チームの契約 on 調査ノード' },
  { locale: 'ja', theme: 'dark', viewport: { name: 'phone', width: 390, height: 844 }, says: '調査ノード の 調査チームの契約 と同じ' },
] as const

/** The mock node, with a unit budget tab whose two nodes' plans report the same subscription (agency#1062). */
async function sameSubscriptionNode(page: Page) {
  await page.route('**/api/about', async route => {
    const about = await (await route.fetch()).json()
    await route.fulfill({ json: { ...about, capabilities: [...about.capabilities, 'budget', 'orgProgress'] } })
  })
  await page.route('**/api/orgs/acme/chart', route => route.fulfill({ json: budgetChart }))
  await page.route('**/api/orgs/acme/teams/*/budget', route => route.fulfill({ json: teamBudget(10) }))
  await page.route('**/api/funding', route => route.fulfill({ json: sameFunding.funding }))
  await page.route('**/api/orgs/acme/progress*', route => route.fulfill({ json: sameFunding }))
}

for (const one of CASES) {
  test(`says on both cards that two subscriptions report the same one, ${one.locale} at ${one.viewport.name} width in ${one.theme}`, async ({ page, request }) => {
    mkdirSync(DIRECTORY, { recursive: true })
    const errors = trackErrors(page)
    await resetNode(request, { chart: 'sample' })
    await sameSubscriptionNode(page)
    await page.setViewportSize(one.viewport)
    await page.goto(`/org/acme/design?tab=budget&lang=${one.locale}&theme=${one.theme}`)
    const note = page.getByText(one.says)
    await expect(note).toBeVisible()
    expect(await pageScrollsSideways(page)).toBe(false)
    await note.evaluate(element => element.closest('section')?.scrollIntoView({ block: 'start' }))
    await screenshot(page, { path: `${DIRECTORY}/funding-same-${one.locale}-${one.viewport.name}-${one.theme}.png`, animations: 'disabled' })
    expect(errors()).toEqual([])
  })
}
