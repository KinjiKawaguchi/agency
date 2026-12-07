import { mkdirSync } from 'node:fs'
import { expect, test } from '@playwright/test'
import type { Me } from '../src/api/clientApi'
import { budgetChart, teamBudget } from '../src/test/unitBudget'
import { pageScrollsSideways, resetNode, trackErrors, screenshot } from './helpers'

// The owner takes a unit's budget off from beside the amount on the Budget tab, not from the edit sheet.
const DIRECTORY = 'e2e-screenshots'
const CASES = [
  { locale: 'ja', theme: 'light', viewport: { name: 'wide', width: 1440, height: 1000 }, word: '予算を外す' },
  { locale: 'ja', theme: 'dark', viewport: { name: 'phone', width: 375, height: 812 }, word: '予算を外す' },
  { locale: 'en', theme: 'light', viewport: { name: 'phone', width: 375, height: 812 }, word: 'Remove the budget' },
  { locale: 'en', theme: 'dark', viewport: { name: 'wide', width: 1440, height: 1000 }, word: 'Remove the budget' },
] as const

for (const one of CASES) {
  test(`draws the removal of the budget beside the amount, ${one.locale} at ${one.viewport.name} width in ${one.theme}`, async ({ page, request }) => {
    mkdirSync(DIRECTORY, { recursive: true })
    const errors = trackErrors(page)
    await resetNode(request, { chart: 'sample' })
    await page.route('**/api/about', async route => {
      const about = await (await route.fetch()).json()
      await route.fulfill({ json: { ...about, capabilities: [...about.capabilities, 'budget', 'unitBudgets', 'unitBudgetChanges'] } })
    })
    await page.route('**/api/me', async route => {
      const me = await (await route.fetch()).json() as Me
      await route.fulfill({ json: { ...me, orgs: me.orgs.map(org => ({ ...org, isRoot: true })), rootChanges: [] } })
    })
    await page.route('**/api/orgs/acme/chart', route => route.fulfill({ json: budgetChart }))
    await page.route('**/api/orgs/acme/teams/*/budget', route => route.fulfill({ json: teamBudget(10) }))
    await page.route('**/api/orgs/acme/budget', route => route.fulfill({ json: {
      org: 'acme', weekStart: '2026-11-30', generatedAt: '2026-12-03T00:00:00Z', total: { spentUsd: 10 },
      units: budgetChart.units.map(unit => ({ unit: unit.id, spentUsd: 10, capUsd: unit.id === 'research' ? 50 : 100, state: 'ok' })),
    } }))
    await page.setViewportSize(one.viewport)
    await page.goto(`/units/research?org=acme&tab=budget&lang=${one.locale}&theme=${one.theme}`)
    const remove = page.getByRole('button', { name: one.word, exact: true })
    await expect(remove).toBeVisible()
    await expect(page.locator('.budget-amount').filter({ has: remove })).toContainText('$50')
    expect(await pageScrollsSideways(page)).toBe(false)
    await remove.scrollIntoViewIfNeeded()
    await screenshot(page, { path: `${DIRECTORY}/unit-budget-remove-${one.locale}-${one.viewport.name}-${one.theme}.png`, animations: 'disabled' })
    expect(errors()).toEqual([])
  })
}
