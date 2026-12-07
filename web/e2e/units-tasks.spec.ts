import { mkdirSync } from 'node:fs'
import { expect, test } from '@playwright/test'
import { pageScrollsSideways, resetNode, trackErrors, screenshot } from './helpers'

// The タスク tab of a unit's page at the three widths of the org screen and in both themes: the layout that jsdom cannot see, and the screenshots for review.
const DIRECTORY = 'e2e-screenshots'
const WIDTHS = [
  { name: 'very-wide', width: 1600, height: 900 },
  { name: 'wide', width: 1100, height: 900 },
  { name: 'phone', width: 390, height: 844 },
] as const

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
  for (const width of WIDTHS) {
    test(`draws the tasks, the projects, the board and the details of a unit in ${theme} at ${width.name} width`, async ({ page, request }) => {
      await resetNode(request, { tickets: true, chart: 'sample', prioritize: true, activity: true, createTicket: true })
      await page.route(/\/api\/orgs\/[^/]+\/chart$/, (route) => route.fulfill({ json: CHART }))
      await page.setViewportSize({ width: width.width, height: width.height })
      await page.goto(`/org/acme/dev?tab=tasks&theme=${theme}&lang=ja`)
      const list = page.getByRole('region', { name: 'タスク' })
      await expect(list.getByRole('button', { name: /^タスク \d+$/ })).toBeVisible()
      await expect(list.getByRole('button', { name: /^[▾▸]?作業中、\d+$/ })).toBeVisible()
      await expect(list.getByText('Ask for a passkey on the sign-in page')).toBeVisible()
      expect(await pageScrollsSideways(page)).toBe(false)
      await screenshot(page, { path: `${DIRECTORY}/unit-tasks-list-${theme}-${width.name}.png`, animations: 'disabled' })
      await expect(page.getByRole('group', { name: /の操作$/ }).getByRole('button', { name: '新しいタスク' })).toBeVisible()
      await screenshot(list.locator('.ut-tools'), { path: `${DIRECTORY}/unit-tasks-tools-list-${theme}-${width.name}.png`, animations: 'disabled' })

      await page.getByRole('button', { name: '新しいタスク' }).click()
      const sheet = page.getByRole('dialog', { name: '新しいタスク' })
      await expect(sheet.getByLabel('題')).toBeFocused()
      await sheet.getByLabel('題').fill('サインインのリンクを直す')
      await sheet.getByLabel('優先度').selectOption('high')
      expect(await pageScrollsSideways(page)).toBe(false)
      await screenshot(page, { path: `${DIRECTORY}/unit-tasks-new-task-${theme}-${width.name}.png`, animations: 'disabled' })
      await page.keyboard.press('Escape')
      await expect(sheet).toBeHidden()

      await list.getByRole('button', { name: /^プロジェクト \d+$/ }).click()
      await expect(list.getByRole('meter')).toBeVisible()
      expect(await pageScrollsSideways(page)).toBe(false)
      await screenshot(page, { path: `${DIRECTORY}/unit-tasks-projects-${theme}-${width.name}.png`, animations: 'disabled' })

      await list.getByRole('button', { name: /^プロジェクト \d+$/ }).click()
      await list.getByRole('button', { name: /Sign in with a passkey/ }).click()
      await expect(list.getByRole('meter')).toBeVisible()
      expect(await pageScrollsSideways(page)).toBe(false)
      await screenshot(page, { path: `${DIRECTORY}/unit-tasks-project-detail-${theme}-${width.name}.png`, animations: 'disabled' })
      await list.getByRole('button', { name: '‹ タスク' }).click()

      await list.getByRole('button', { name: /^タスク \d+$/ }).click()
      await list.getByRole('button', { name: 'ボード' }).click()
      await expect(list.getByRole('group', { name: 'タスクのボード' })).toBeVisible()
      expect(await pageScrollsSideways(page)).toBe(false)
      await screenshot(page, { path: `${DIRECTORY}/unit-tasks-board-${theme}-${width.name}.png`, animations: 'disabled' })
      await expect(page.getByRole('group', { name: /の操作$/ }).getByRole('button', { name: '新しいタスク' })).toBeVisible()
      await screenshot(list.locator('.ut-tools'), { path: `${DIRECTORY}/unit-tasks-tools-board-${theme}-${width.name}.png`, animations: 'disabled' })

      await list.getByRole('button', { name: /app#13/ }).click()
      await expect(list.getByRole('heading', { level: 2, name: 'Ask for a passkey on the sign-in page' })).toBeVisible()
      await expect(list.getByRole('combobox', { name: '優先度' })).toBeVisible()
      expect(await pageScrollsSideways(page)).toBe(false)
      await screenshot(page, { path: `${DIRECTORY}/unit-tasks-detail-${theme}-${width.name}.png`, animations: 'disabled' })
    })
  }
}
