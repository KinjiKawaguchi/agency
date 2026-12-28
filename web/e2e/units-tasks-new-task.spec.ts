import { mkdirSync } from 'node:fs'
import { expect, test, type Page } from '@playwright/test'
import { enrolBrowser, pageScrollsSideways, resetNode, trackErrors, screenshot, openHandled } from './helpers'

// The sheet that asks for a new task in the states a reviewer looks at: nothing typed (the button disabled), a title past 200 characters (the counter and its line), a unit of two
// teams (the project choices change with the team), and each of the two refusals told where decisions are, with the way to discard it (a refusal is not sent again).
const DIRECTORY = 'e2e-screenshots'
const WIDTHS = [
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
const CHART = {
  org: 'acme',
  label: 'Acme',
  version: 1,
  shape: 2,
  units: [unit('acme', 'Acme'), unit('dev', '開発', 'acme'), unit('app', 'アプリ', 'dev', true), unit('site', 'サイト', 'dev', true)],
  members: [],
}

let errors: () => string[]

test.beforeEach(({ page }) => {
  mkdirSync(DIRECTORY, { recursive: true })
  errors = trackErrors(page)
})

test.afterEach(() => {
  expect(errors()).toEqual([])
})

/** The unit's two teams: the node's answer with a second team (`site`) that has a place of its own and a project of its own. */
async function withTwoTeams(page: Page): Promise<void> {
  await page.route(/\/api\/orgs\/[^/]+\/chart$/, (route) => route.fulfill({ json: CHART }))
  await page.route('**/api/orgs/acme/tickets', async (route) => {
    const answer = await route.fetch()
    const body = (await answer.json()) as { teams: Array<Record<string, unknown> & { epics: Array<Record<string, unknown>> }> }
    const first = body.teams[0]
    if (first === undefined) return route.fulfill({ response: answer, json: body })
    const epic = first.epics[0] ?? {}
    const second = { ...first, team: 'site', createWith: 'site', withoutEpic: [], epics: [{ ...epic, ref: 'site#5', title: 'Launch the site', createWith: 'site#5', children: [] }] }
    return route.fulfill({ response: answer, json: { ...body, teams: [first, second] } })
  })
}

async function openSheet(page: Page, theme: 'light' | 'dark', width: (typeof WIDTHS)[number]): Promise<void> {
  await page.setViewportSize({ width: width.width, height: width.height })
  await page.goto(`/org/acme/dev?tab=tasks&theme=${theme}&lang=ja`)
  await page.getByRole('button', { name: 'タスクを追加' }).click()
  await expect(page.getByRole('dialog', { name: '新しいタスク' })).toBeVisible()
}

for (const theme of ['light', 'dark'] as const) {
  for (const width of WIDTHS) {
    test(`draws the sheet with nothing typed and with a title that is too long, in ${theme} at ${width.name} width`, async ({ page, request }) => {
      await resetNode(request, { tickets: true, chart: 'sample', createTicket: true })
      await withTwoTeams(page)
      await openSheet(page, theme, width)
      const sheet = page.getByRole('dialog', { name: '新しいタスク' })
      await expect(sheet.getByRole('button', { name: '作る' })).toBeDisabled()
      expect(await pageScrollsSideways(page)).toBe(false)
      await screenshot(page, { path: `${DIRECTORY}/new-task-sheet-empty-${theme}-${width.name}.png`, animations: 'disabled' })
      await sheet.getByLabel('題').fill('あ'.repeat(201))
      await expect(sheet.getByText('題は 200 字までです。')).toBeVisible()
      await expect(sheet.getByRole('button', { name: '作る' })).toBeDisabled()
      await screenshot(page, { path: `${DIRECTORY}/new-task-sheet-too-long-${theme}-${width.name}.png`, animations: 'disabled' })
    })

    test(`draws the sheet of a unit with two teams before and after the team is changed, in ${theme} at ${width.name} width`, async ({ page, request }) => {
      await resetNode(request, { tickets: true, chart: 'sample', createTicket: true })
      await withTwoTeams(page)
      await openSheet(page, theme, width)
      const sheet = page.getByRole('dialog', { name: '新しいタスク' })
      await expect(sheet.getByLabel('チーム')).toHaveValue('app')
      await expect(sheet.getByLabel('プロジェクト').locator('option')).toHaveCount(2)
      await screenshot(page, { path: `${DIRECTORY}/new-task-sheet-teams-app-${theme}-${width.name}.png`, animations: 'disabled' })
      await sheet.getByLabel('チーム').selectOption('site')
      await expect(sheet.getByLabel('プロジェクト').locator('option')).toHaveCount(2)
      await expect(sheet.getByLabel('プロジェクト')).toContainText('Launch the site')
      await screenshot(page, { path: `${DIRECTORY}/new-task-sheet-teams-site-${theme}-${width.name}.png`, animations: 'disabled' })
    })

    for (const [status, name, sentence] of [
      [404, 'harness', 'このチームのボードは、ここからはタスクを受け付けません。'],
      [403, 'owner', 'このタスクを作れるのは、このチームの既定の回答者だけです。'],
    ] as const) {
      test(`draws the refusal ${status} of a new task where decisions are told, in ${theme} at ${width.name} width`, async ({ page, request }) => {
        await resetNode(request, { tickets: true, chart: 'sample', createTicket: true })
        await enrolBrowser(page, request)
        await withTwoTeams(page)
        await page.route('**/api/orgs/acme/teams/*/envelopes', (route) => route.fulfill({ status, contentType: 'application/json', body: JSON.stringify({ error: 'refused' }) }))
        await openSheet(page, theme, width)
        const sheet = page.getByRole('dialog', { name: '新しいタスク' })
        await sheet.getByLabel('題').fill('サインインのリンクを直す')
        await sheet.getByRole('button', { name: '作る' }).click()
        await page.getByRole('navigation', { name: 'メインメニュー' }).getByRole('link', { name: /インボックス/ }).click()
        const failed = (await openHandled(page, '対応済み')).locator('li.decided.is-kept.is-failed')
        await expect(failed.getByText(sentence)).toBeVisible()
        // A refusal will not change by trying again: only discarding is offered.
        await expect(failed.getByRole('button', { name: /再送信/ })).toHaveCount(0)
        await expect(failed.getByRole('button', { name: /破棄/ })).toBeVisible()
        expect(await pageScrollsSideways(page)).toBe(false)
        await screenshot(page, { path: `${DIRECTORY}/new-task-refused-${name}-${theme}-${width.name}.png`, animations: 'disabled' })
      })
    }
  }
}
