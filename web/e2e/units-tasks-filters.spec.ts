import { mkdirSync } from 'node:fs'
import { expect, test } from '@playwright/test'
import { pageScrollsSideways, resetNode, trackErrors, screenshot } from './helpers'

// The filters of a unit's タスク tab: one icon button that opens rows of chips, and the choices made as chips under it. The layout that jsdom cannot see, and the screenshots for review.
const DIRECTORY = 'e2e-screenshots'
const WIDTHS = [
  { name: 'wide', width: 1100, height: 900 },
  { name: 'phone', width: 390, height: 844 },
] as const

const unit = (id: string, label: string, parent?: string, team = false) => ({ id, label, ...(parent === undefined ? {} : { parent }), ...(team ? { team: { node: 'https://alice.example' } } : {}), holds: { people: 0, agents: 0 } })
const CHART = { org: 'acme', label: 'Acme', version: 1, shape: 2, units: [unit('acme', 'Acme'), unit('dev', 'Development', 'acme'), unit('app', 'App', 'dev', true)], members: [] }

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
    for (const width of WIDTHS) {
      test(`the filters of the tasks are an icon button and chips, in ${lang} ${theme} at ${width.name} width`, async ({ page, request }) => {
        const words = lang === 'en' ? { filter: 'Filter', priority: 'Priority', assignee: 'Assignee', applied: 'Conditions applied' } : { filter: '絞り込み', priority: '優先度', assignee: '担当', applied: 'かけている条件' }
        await resetNode(request, { tickets: true, chart: 'sample' })
        await page.route(/\/api\/orgs\/[^/]+\/chart$/, (route) => route.fulfill({ json: CHART }))
        await page.setViewportSize({ width: width.width, height: width.height })
        await page.goto(`/org/acme/dev?tab=tasks&theme=${theme}&lang=${lang}`)
        const filters = page.locator('.ut-filters')
        await expect(filters).toBeVisible()
        expect(await filters.locator('select').count()).toBe(0)
        const button = filters.getByRole('button', { name: new RegExp(`^${words.filter}`) })
        const box = (await button.boundingBox())!
        const least = width.name === 'phone' ? 44 : 28
        expect(box.width).toBeGreaterThanOrEqual(least)
        expect(box.height).toBeGreaterThanOrEqual(least)
        await screenshot(page, { path: `${DIRECTORY}/unit-tasks-filters-closed-${lang}-${theme}-${width.name}.png`, animations: 'disabled' })

        await button.click()
        // It stays under the pointer: the choices open under it, and the states beside it give way.
        expect((await button.boundingBox())!.y).toBeCloseTo(box.y, 0)
        await filters.getByRole('group', { name: words.priority }).getByRole('button', { name: /Deferred|後回し/ }).click()
        await filters.getByRole('group', { name: words.assignee }).getByRole('button', { name: 'bob' }).click()
        expect(await pageScrollsSideways(page)).toBe(false)
        await screenshot(page, { path: `${DIRECTORY}/unit-tasks-filters-open-${lang}-${theme}-${width.name}.png`, animations: 'disabled' })

        await page.keyboard.press('Escape')
        await expect(filters.getByRole('group', { name: words.priority })).toBeHidden()
        await expect(button).toBeFocused()
        const chips = filters.getByRole('group', { name: words.applied })
        await expect(chips.getByRole('button')).toHaveCount(3)
        const under = (await chips.boundingBox())!
        expect(under.y).toBeGreaterThanOrEqual(box.y + box.height - 1)
        expect(under.x + under.width).toBeLessThanOrEqual(width.width + 1)
        expect(await pageScrollsSideways(page)).toBe(false)
        await screenshot(page, { path: `${DIRECTORY}/unit-tasks-filters-chips-${lang}-${theme}-${width.name}.png`, animations: 'disabled' })

        await chips.getByRole('button').last().click()
        await expect(chips).toBeHidden()
      })
    }
  }
}
