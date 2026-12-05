import { mkdirSync } from 'node:fs'
import { expect, test, type Page } from '@playwright/test'
import type { ChartUnit, OrgChart } from '../src/api/clientApi'
import { teamBudget } from '../src/test/unitBudget'
import { enrolBrowser, pageScrollsSideways, resetNode, screenshot, trackErrors } from './helpers'

// The token use of each team under a unit's Budget tab: the layout jsdom cannot see, and the captures for review.
const DIRECTORY = 'e2e-screenshots'
const VIEWPORTS = [
  { name: 'wide', width: 1280, height: 1000 },
  { name: 'phone', width: 390, height: 844 },
] as const

const unit = (id: string, label: string, parent?: string, hasTeam = true): ChartUnit => ({
  id, label, holds: { people: 1, agents: 2 }, ...(parent === undefined ? {} : { parent }), ...(hasTeam ? { team: { node: 'https://alice.example' } } : {}),
})
const chart: OrgChart = { org: 'acme', label: 'Sample org', version: 1, shape: 2, members: [], units: [unit('product', 'Product', undefined, false), unit('app', 'App', 'product'), unit('site', 'Site', 'product')] }

async function openBudget(page: Page): Promise<void> {
  await page.route('**/api/about', async (route) => {
    const about = await (await route.fetch()).json()
    await route.fulfill({ json: { ...about, capabilities: [...about.capabilities, 'budget'] } })
  })
  await page.route('**/api/orgs/acme/chart', (route) => route.fulfill({ json: chart }))
  await page.route('**/api/orgs/acme/teams/*/budget', (route) => route.fulfill({ json: teamBudget(10) }))
}

let errors: () => string[]

test.beforeEach(({ page }) => {
  mkdirSync(DIRECTORY, { recursive: true })
  errors = trackErrors(page)
})

test.afterEach(() => {
  expect(errors()).toEqual([])
})

for (const lang of ['en', 'ja'] as const) {
  for (const theme of ['light', 'dark'] as const) {
    for (const viewport of VIEWPORTS) {
      test(`the budget tab ends with one token section for each team, in ${lang} ${theme} at ${viewport.name} width`, async ({ page, request }) => {
        await resetNode(request, { usage: true, chart: 'sample' })
        await enrolBrowser(page, request)
        await openBudget(page)
        await page.setViewportSize({ width: viewport.width, height: viewport.height })
        await page.goto(`/org/acme/product?tab=budget&theme=${theme}&lang=${lang}`)
        const headings = page.locator('.budget-section h3')
        await expect(page.getByRole('table')).toHaveCount(2)
        await expect(page.locator('.budget-section .columns-chart')).toHaveCount(2)
        // The tokens come last on the tab.
        const last = headings.last()
        await expect(last).toContainText(lang === 'en' ? 'Site team tokens' : 'Site')
        expect(await pageScrollsSideways(page)).toBe(false)
        await page.locator('.budget-section').nth(-2).scrollIntoViewIfNeeded()
        await screenshot(page, { path: `${DIRECTORY}/budget-token-use-${lang}-${theme}-${viewport.name}.png`, animations: 'disabled', fullPage: true })
      })
    }
  }
}
