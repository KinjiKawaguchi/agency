import { mkdirSync } from 'node:fs'
import { expect, test, type Page } from '@playwright/test'
import type { UnitBudget } from '../src/api/clientApi'
import { budgetChart, teamBudget } from '../src/test/unitBudget'
import { pageScrollsSideways, resetNode, screenshot } from './helpers'

const DIRECTORY = 'e2e-screenshots'

/** The unit `design` within its budget, and over it (it spent more, and gave more to the units below than it has). */
const STATES: readonly { name: string; budget: Partial<UnitBudget>; amount: string }[] = [
  { name: 'within', budget: { capUsd: 200, spentUsd: 100, state: 'ok', givenUsd: 150 }, amount: '$200' },
  { name: 'over', budget: { capUsd: 100, spentUsd: 130, state: 'over', givenUsd: 120, exceeded: true }, amount: '$100' },
]

async function budgetNode(page: Page, budget: Partial<UnitBudget>) {
  await page.route('**/api/about', async route => {
    const about = await (await route.fetch()).json()
    await route.fulfill({ json: { ...about, capabilities: [...about.capabilities, 'budget', 'unitBudgets'] } })
  })
  await page.route('**/api/orgs/acme/chart', route => route.fulfill({ json: budgetChart }))
  await page.route('**/api/orgs/acme/teams/*/budget', route => route.fulfill({ json: teamBudget(10) }))
  await page.route('**/api/orgs/acme/budget', route => route.fulfill({ json: {
    org: 'acme', weekStart: '2026-11-30', generatedAt: '2026-12-03T00:00:00Z', total: { spentUsd: 10 },
    units: budgetChart.units.map(unit => unit.id === 'design' ? { unit: 'design', spentUsd: 10, ...budget } : { unit: unit.id, spentUsd: 10, capUsd: 40, state: 'ok' }),
  } }))
}

for (const state of STATES) for (const locale of ['ja', 'en'] as const) for (const theme of ['light', 'dark'] as const) {
  test(`a unit ${state.name} its budget says its budget once at each bar, in ${locale} and ${theme}`, async ({ page, request }) => {
    mkdirSync(DIRECTORY, { recursive: true })
    await resetNode(request, { chart: 'sample' })
    await budgetNode(page, state.budget)
    await page.setViewportSize({ width: 1440, height: 1000 })
    await page.goto(`/units/design?org=acme&tab=budget&lang=${locale}&theme=${theme}`)
    await expect(page.locator('.budget-allocation .gauge-box')).not.toHaveCount(0)
    const said = await page.locator('.gauge-box:has(.gauge-limit-label)').evaluateAll((bars, amount) => bars
      .filter(bar => bar.closest('.sub-card') === null).map(bar => (bar.textContent ?? '').split(amount).length - 1), state.amount)
    expect(said).toEqual([1, 1])
    await expect(page.locator('.budget-allocation .budget-scale')).toHaveCount(0)
    expect(await pageScrollsSideways(page)).toBe(false)
    await screenshot(page, { path: `${DIRECTORY}/budget-bars-${state.name}-${locale}-${theme}.png`, animations: 'disabled' })
  })
}
