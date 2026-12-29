import { mkdirSync } from 'node:fs'
import { expect, test, type Page } from '@playwright/test'
import type { UnitBudget } from '../src/api/clientApi'
import { budgetChart, teamBudget } from '../src/test/unitBudget'
import { behindInfo, pageScrollsSideways, resetNode, screenshot } from './helpers'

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

for (const locale of ['ja', 'en'] as const) for (const theme of ['light', 'dark'] as const) for (const width of [1440, 390]) {
  test(`a unit over its budget says so on one line, in ${locale} and ${theme} at ${width} px`, async ({ page, request }) => {
    mkdirSync(DIRECTORY, { recursive: true })
    await resetNode(request, { chart: 'sample' })
    await budgetNode(page, { capUsd: 100, spentUsd: 130, state: 'over', givenUsd: 120, exceeded: true })
    await page.setViewportSize({ width, height: 900 })
    await page.goto(`/org/acme/design?tab=budget&lang=${locale}&theme=${theme}`)
    await expect(page.locator('.budget-over')).toHaveText(locale === 'ja'
      ? ['予算を $30 超えています', '配った予算の合計が、$20 多くなっています']
      : ['$30 over budget', 'The budgets given out add up to $20 too much'])
    const heights = await page.locator('.budget-over').evaluateAll(lines => lines.map(line => line.getBoundingClientRect().height))
    for (const height of heights) expect(height).toBeLessThan(24)
    expect(await pageScrollsSideways(page)).toBe(false)
    await screenshot(page, { path: `${DIRECTORY}/budget-over-${locale}-${theme}-${width}.png`, animations: 'disabled' })
  })

  test(`a unit with no budget says so in one line, in ${locale} and ${theme} at ${width} px`, async ({ page, request }) => {
    mkdirSync(DIRECTORY, { recursive: true })
    await resetNode(request, { chart: 'sample' })
    await budgetNode(page, {})
    await page.setViewportSize({ width, height: 900 })
    await page.goto(`/org/acme/design?tab=budget&lang=${locale}&theme=${theme}`)
    await expect(page.locator('.budget-unset')).toContainText(locale === 'ja' ? '予算は未設定です' : 'No budget is set')
    expect(await pageScrollsSideways(page)).toBe(false)
    await screenshot(page, { path: `${DIRECTORY}/budget-unset-${locale}-${theme}-${width}.png`, animations: 'disabled' })
  })
}

for (const state of STATES) for (const locale of ['ja', 'en'] as const) for (const theme of ['light', 'dark'] as const) {
  test(`a unit ${state.name} its budget shows its cap once above a plain bar, in ${locale} and ${theme}`, async ({ page, request }) => {
    mkdirSync(DIRECTORY, { recursive: true })
    await resetNode(request, { chart: 'sample' })
    await budgetNode(page, state.budget)
    await page.setViewportSize({ width: 1440, height: 1000 })
    await page.goto(`/org/acme/design?tab=budget&lang=${locale}&theme=${theme}`)
    await expect(page.locator('.budget-allocation .gauge-box')).not.toHaveCount(0)
    const weekly = page.getByRole('region', { name: locale === 'ja' ? '週次予算' : 'Weekly budget', exact: true })
    const meter = weekly.getByRole('meter')
    await expect(meter).toHaveAttribute('aria-valuenow', String(state.budget.spentUsd))
    await expect(meter).toHaveAccessibleName(new RegExp(state.amount.replace('$', '\\$')))
    await expect(weekly.locator('.budget-sum')).toContainText(`/ ${state.amount}`)
    await expect(weekly.locator('.gauge-box')).toHaveText('')
    await expect(weekly.locator('.limit, .gauge-caution, .gauge-limit-label')).toHaveCount(0)
    expect((await weekly.innerText()).split(state.amount)).toHaveLength(2)
    const colour = await weekly.locator(state.name === 'over' ? '.budget-over' : '.budget-number').evaluate(el => getComputedStyle(el).color)
    await expect(meter.locator('i')).toHaveCSS('background-color', colour)
    const label = locale === 'ja' ? '「週次予算」について' : 'About “Weekly budget”'
    await behindInfo(page, label, page.getByText(locale === 'ja' ? '11月30日 から' : 'Since Nov 30', { exact: true }))
    expect(await pageScrollsSideways(page)).toBe(false)
    await screenshot(page, { path: `${DIRECTORY}/budget-bars-${state.name}-${locale}-${theme}.png`, animations: 'disabled' })
  })
}
