import { mkdirSync } from 'node:fs'
import { expect, test } from '@playwright/test'
import { pageScrollsSideways, resetNode, trackErrors, screenshot } from './helpers'

// The priority row of a task's and a project's detail in its two shapes (a picker where the node takes priorities, and the sentence where it does not): the captures of it, in both
// themes, for review. The board of one unit and its details are drawn at the width of the org screen's wide layout.
const DIRECTORY = 'e2e-screenshots'

const unit = (id: string, label: string, parent?: string, team = false) => ({
  id,
  label,
  ...(parent === undefined ? {} : { parent }),
  ...(team ? { team: { node: 'https://alice.example' } } : {}),
  holds: { people: 0, agents: 0 },
})
const CHART = { org: 'acme', label: 'Acme', version: 1, shape: 2, units: [unit('acme', 'Acme'), unit('dev', '開発', 'acme'), unit('app', 'アプリ', 'dev', true)], members: [] }

let errors: () => string[]

test.beforeEach(({ page }) => {
  mkdirSync(DIRECTORY, { recursive: true })
  errors = trackErrors(page)
})

test.afterEach(() => {
  expect(errors()).toEqual([])
})

for (const theme of ['light', 'dark'] as const) {
  test(`draws the priority row as a picker where the node takes priorities, in ${theme}`, async ({ page, request }) => {
    await resetNode(request, { tickets: true, chart: 'sample', prioritize: true, activity: true })
    await page.route(/\/api\/orgs\/[^/]+\/chart$/, (route) => route.fulfill({ json: CHART }))
    await page.setViewportSize({ width: 1100, height: 900 })
    await page.goto(`/org/acme/dev?tab=tasks&theme=${theme}&lang=ja`)
    const list = page.getByRole('region', { name: 'タスク' })
    await list.getByRole('button', { name: /Ask for a passkey on the sign-in page/ }).click()
    const picker = page.locator('.units-side').getByRole('combobox', { name: '優先度' })
    await expect(picker).toBeVisible()
    await picker.focus()
    expect(await pageScrollsSideways(page)).toBe(false)
    await screenshot(page, { path: `${DIRECTORY}/unit-tasks-priority-picker-${theme}.png`, animations: 'disabled' })
  })

  test(`draws the priority row as an icon, a word and the sentence where the node does not take priorities, in ${theme}`, async ({ page, request }) => {
    await resetNode(request, { tickets: true, chart: 'sample', activity: true })
    await page.route(/\/api\/orgs\/[^/]+\/chart$/, (route) => route.fulfill({ json: CHART }))
    await page.setViewportSize({ width: 1100, height: 900 })
    await page.goto(`/org/acme/dev?tab=tasks&theme=${theme}&lang=ja`)
    const list = page.getByRole('region', { name: 'タスク' })
    await list.getByRole('button', { name: /Ask for a passkey on the sign-in page/ }).click()
    await expect(page.locator('.units-side').getByText('（このボードは、ここからは変えられません）')).toBeVisible()
    expect(await pageScrollsSideways(page)).toBe(false)
    await screenshot(page, { path: `${DIRECTORY}/unit-tasks-priority-cannot-task-${theme}.png`, animations: 'disabled' })

    await page.getByRole('button', { name: 'タスクを閉じる' }).click()
    await list.getByRole('button', { name: 'プロジェクト', exact: true }).click()
    await list.getByRole('button', { name: /Sign in with a passkey/ }).click()
    await expect(page.locator('.units-side').getByText('（このボードは、ここからは変えられません）')).toBeVisible()
    await screenshot(page, { path: `${DIRECTORY}/unit-tasks-priority-cannot-project-${theme}.png`, animations: 'disabled' })
  })
}
