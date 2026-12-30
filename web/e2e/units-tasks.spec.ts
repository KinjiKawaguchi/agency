import { mkdirSync } from 'node:fs'
import { expect, test } from '@playwright/test'
import { pageScrollsSideways, resetNode, trackErrors, screenshot } from './helpers'
import sampleTickets from '../../testdata/client/tickets.json' with { type: 'json' }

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

for (const lang of ['ja', 'en'] as const) {
  for (const theme of ['light', 'dark'] as const) {
    for (const { width, height, name } of WIDTHS.filter(({ name }) => name !== 'wide')) {
      test(`opens groups and nested tasks with the keyboard in ${lang} and ${theme} at ${name} width`, async ({ page, request }) => {
        await resetNode(request, { tickets: true, chart: 'sample', activity: true, createTicket: true })
        await page.route(/\/api\/orgs\/[^/]+\/chart$/, (route) => route.fulfill({ json: CHART }))
        await page.route(/\/api\/orgs\/[^/]+\/tickets$/, (route) => route.fulfill({ json: sampleTickets }))
        await page.setViewportSize({ width, height })
        await page.goto(`/org/acme/dev?tab=tasks&theme=${theme}&lang=${lang}`)
        const group = page.locator('.ut-views')
        const capture = async (view: string) => {
          expect(await pageScrollsSideways(page)).toBe(false)
          if (name === 'phone') await group.evaluate((el) => el.scrollIntoView({ block: 'start' }))
          await screenshot(page, { path: `${DIRECTORY}/unit-${view}-${lang}-${theme}-${name}.png`, animations: 'disabled' })
        }
        await expect(page.locator('.ut-under .ut-under .ut-blocked')).toBeVisible()
        const milestones = group.getByRole('button', { name: lang === 'ja' ? 'マイルストーン' : 'Milestones' })
        await expect(milestones).toBeVisible()
        await capture('tree')
        await milestones.focus()
        await page.keyboard.press('Enter')
        await expect(page.getByRole('region', { name: 'Version 1.0' })).toBeVisible()
        await capture('milestones')
        await page.keyboard.press('ArrowRight')
        await page.keyboard.press('Space')
        const iteration = page.getByRole('region', { name: 'Iteration 13' })
        await expect(iteration.locator('.ut-blocked')).toBeVisible()
        await capture('iterations')
        await iteration.getByRole('button', { name: /Explain passkeys/ }).focus()
        await page.keyboard.press('Enter')
        await expect(page.getByRole('heading', { name: /Explain passkeys/ })).toBeVisible()
        await page.keyboard.press('Escape')
        await expect(iteration.getByRole('button', { name: /Explain passkeys/ })).toBeFocused()
      })
    }
  }
}

for (const theme of ['light', 'dark'] as const) {
  for (const width of WIDTHS) {
    test(`draws the tasks, the projects, the board and the details of a unit in ${theme} at ${width.name} width`, async ({ page, request }) => {
      await resetNode(request, { tickets: true, chart: 'sample', prioritize: true, activity: true, createTicket: true })
      await page.route(/\/api\/orgs\/[^/]+\/chart$/, (route) => route.fulfill({ json: CHART }))
      await page.setViewportSize({ width: width.width, height: width.height })
      await page.goto(`/org/acme/dev?tab=tasks&theme=${theme}&lang=ja`)
      const list = page.getByRole('region', { name: 'タスク' })
      const side = page.locator('.units-side')
      await expect(list.getByRole('group', { name: '表示' })).toBeVisible()
      await expect(list.getByRole('button', { name: 'タスクを追加' })).toBeVisible()
      // The views and the button that asks for a task are on one line, at the width of a phone too.
      const line = await list.locator('.ut-top > *').evaluateAll((parts) => parts.map((part) => part.getBoundingClientRect().top + part.getBoundingClientRect().height / 2))
      expect(line).toHaveLength(2)
      expect(Math.max(...line) - Math.min(...line)).toBeLessThan(1)
      await expect(list.getByText('Ask for a passkey on the sign-in page')).toBeVisible()
      expect(await pageScrollsSideways(page)).toBe(false)
      await screenshot(page, { path: `${DIRECTORY}/unit-tasks-tree-${theme}-${width.name}.png`, animations: 'disabled' })

      await list.getByRole('button', { name: '一覧' }).click()
      await expect(list.getByRole('button', { name: /^作業中、\d+$/ })).toBeVisible()
      expect(await pageScrollsSideways(page)).toBe(false)
      await screenshot(page, { path: `${DIRECTORY}/unit-tasks-list-${theme}-${width.name}.png`, animations: 'disabled' })
      await screenshot(list.locator('.ut-top'), { path: `${DIRECTORY}/unit-tasks-tools-list-${theme}-${width.name}.png`, animations: 'disabled' })

      await list.getByRole('button', { name: 'タスクを追加' }).click()
      const sheet = page.getByRole('dialog', { name: '新しいタスク' })
      await expect(sheet.getByLabel('題')).toBeFocused()
      await sheet.getByLabel('題').fill('サインインのリンクを直す')
      await sheet.getByLabel('優先度').selectOption('high')
      expect(await pageScrollsSideways(page)).toBe(false)
      await screenshot(page, { path: `${DIRECTORY}/unit-tasks-new-task-${theme}-${width.name}.png`, animations: 'disabled' })
      await page.keyboard.press('Escape')
      await expect(sheet).toBeHidden()

      await list.getByRole('button', { name: 'プロジェクト', exact: true }).click()
      const project = list.locator('.ut-project-heading').first()
      const title = project.getByText('Sign in with a passkey', { exact: true })
      const ring = project.getByRole('img', { name: /^\d+ \/ \d+$/ })
      await expect(ring).toBeVisible()
      const titleBox = (await title.boundingBox())!
      const ringBox = (await ring.boundingBox())!
      expect(ringBox.x).toBeGreaterThanOrEqual(titleBox.x + titleBox.width)
      expect(Math.abs(titleBox.y + titleBox.height / 2 - ringBox.y - ringBox.height / 2)).toBeLessThan(1)
      expect(await pageScrollsSideways(page)).toBe(false)
      await screenshot(page, { path: `${DIRECTORY}/unit-tasks-projects-${theme}-${width.name}.png`, animations: 'disabled' })

      await project.getByRole('button', { name: /^Sign in with a passkey(?!の進みの推移)/ }).click()
      await expect(side.getByRole('meter')).toBeVisible()
      expect(await pageScrollsSideways(page)).toBe(false)
      await screenshot(page, { path: `${DIRECTORY}/unit-tasks-project-detail-${theme}-${width.name}.png`, animations: 'disabled' })
      await side.getByRole('button', { name: 'プロジェクトを閉じる' }).click()

      await list.getByRole('button', { name: 'ボード' }).click()
      await expect(list.getByRole('group', { name: 'タスクのボード' })).toBeVisible()
      expect(await pageScrollsSideways(page)).toBe(false)
      await screenshot(page, { path: `${DIRECTORY}/unit-tasks-board-${theme}-${width.name}.png`, animations: 'disabled' })
      await expect(list.getByRole('button', { name: 'タスクを追加' })).toBeVisible()
      await screenshot(list.locator('.ut-top'), { path: `${DIRECTORY}/unit-tasks-tools-board-${theme}-${width.name}.png`, animations: 'disabled' })

      await list.getByRole('button', { name: /app#13/ }).click()
      await expect(side.getByRole('heading', { level: 2, name: 'Ask for a passkey on the sign-in page' })).toBeVisible()
      await expect(side.getByRole('combobox', { name: '優先度' })).toBeVisible()
      expect(await pageScrollsSideways(page)).toBe(false)
      await screenshot(page, { path: `${DIRECTORY}/unit-tasks-detail-${theme}-${width.name}.png`, animations: 'disabled' })
    })
  }
}

// A unit of two teams that read one board: every row has all its tags (project, team, pull request, person), the most a row carries. The tags give way
// before the title: none overlaps another part of its row or leaves it, and a title keeps room for its first words.
const TWO_TEAMS = { ...CHART, units: [unit('acme', 'Acme'), unit('dev', '開発', 'acme', true), unit('app', 'アプリ', 'dev', true)] }
const BOTH_TEAMS = {
  ...sampleTickets,
  teams: [
    { ...sampleTickets.teams[0], team: 'dev' },
    { ...sampleTickets.teams[0], team: 'app', withoutEpic: [] },
  ],
}
/** A title narrower than this shows only a letter or two of a word. */
const TITLE_ROOM = 72
/** A tag narrower than this (its padding, a letter and the ellipsis) shows nothing of its text. */
const TAG_ROOM = 34

/** The parts of each row that overlap another part or leave the row, the titles with less room than TITLE_ROOM, and the tags with less than TAG_ROOM. */
async function crowded(page: import('@playwright/test').Page): Promise<string[]> {
  return page.evaluate(({ titleRoom, tagRoom }) => {
    const found: string[] = []
    const parts = '.ut-ref, .ut-title, .ut-tag, .gauge-box, .pp-name, .pp-track, .pp-total, .pp-since, .pp-waiting, .pp-open'
    for (const row of document.querySelectorAll<HTMLElement>('.ut-list .ut-row, .ut-projects .ut-row, .pp-row')) {
      const box = row.getBoundingClientRect()
      const named = [...row.querySelectorAll<HTMLElement>(parts)].filter((part) => part.getClientRects().length > 0)
      const label = (part: Element) => `${part.className} "${part.textContent?.slice(0, 30)}"`
      for (const part of named) {
        const one = part.getBoundingClientRect()
        if (one.left < box.left - 1 || one.right > box.right + 1) found.push(`${label(part)} leaves its row`)
      }
      named.forEach((part, index) => {
        const one = part.getBoundingClientRect()
        for (const other of named.slice(index + 1)) {
          if (part.contains(other) || other.contains(part)) continue
          const two = other.getBoundingClientRect()
          const width = Math.min(one.right, two.right) - Math.max(one.left, two.left)
          const height = Math.min(one.bottom, two.bottom) - Math.max(one.top, two.top)
          if (width > 1 && height > 1) found.push(`${label(part)} overlaps ${label(other)}`)
        }
      })
      for (const title of row.querySelectorAll<HTMLElement>('.ut-title, .pp-name strong')) {
        if (title.getBoundingClientRect().width < titleRoom) found.push(`${label(title)} has ${Math.round(title.getBoundingClientRect().width)} px`)
      }
      for (const tag of row.querySelectorAll<HTMLElement>('.ut-tag')) {
        if (tag.getBoundingClientRect().width < tagRoom) found.push(`${label(tag)} has ${Math.round(tag.getBoundingClientRect().width)} px`)
      }
    }
    return found
  }, { titleRoom: TITLE_ROOM, tagRoom: TAG_ROOM })
}

for (const theme of ['light', 'dark'] as const) {
  for (const width of WIDTHS) {
    test(`a row with every tag keeps its title readable and its tags apart in ${theme} at ${width.name} width`, async ({ page, request }) => {
      await resetNode(request, { tickets: true, chart: 'sample', activity: true })
      await page.route(/\/api\/orgs\/[^/]+\/chart$/, (route) => route.fulfill({ json: TWO_TEAMS }))
      await page.route(/\/api\/orgs\/[^/]+\/tickets$/, (route) => route.fulfill({ json: BOTH_TEAMS }))
      await page.setViewportSize({ width: width.width, height: width.height })
      await page.goto(`/org/acme/dev?tab=tasks&theme=${theme}&lang=ja`)
      const list = page.getByRole('region', { name: 'タスク' })
      await list.getByRole('button', { name: '一覧' }).click()
      await expect(list.getByText('チーム アプリ').first()).toBeVisible()
      expect(await crowded(page)).toEqual([])
      await screenshot(page, { path: `${DIRECTORY}/unit-tasks-tags-list-${theme}-${width.name}.png`, animations: 'disabled' })

      await list.getByRole('button', { name: 'プロジェクト', exact: true }).click()
      await expect(list.locator('.ut-project-heading').getByRole('img', { name: /^\d+ \/ \d+$/ }).first()).toBeVisible()
      expect(await crowded(page)).toEqual([])
      await screenshot(page, { path: `${DIRECTORY}/unit-tasks-tags-projects-${theme}-${width.name}.png`, animations: 'disabled' })
    })
  }
}

test('brings the last view fully into the phone row and keeps the task button in reach', async ({ page, request }) => {
  await resetNode(request, { tickets: true, chart: 'sample', createTicket: true })
  await page.setViewportSize({ width: 390, height: 844 })
  await page.goto('/org/acme/app?tab=tasks&lang=ja')
  const views = page.getByRole('group', { name: '表示', exact: true })
  const tree = views.getByRole('button', { name: 'ツリー' })
  const list = views.getByRole('button', { name: '一覧' })
  const add = page.getByRole('button', { name: 'タスクを追加' })
  await expect(tree.locator('use')).toHaveAttribute('href', '#i-org-chart')
  await expect(tree).toHaveAttribute('aria-pressed', 'true')
  expect(await views.evaluate((row) => row.scrollWidth)).toBeGreaterThan(await views.evaluate((row) => row.clientWidth))
  await tree.focus()
  for (const name of ['ボード', 'プロジェクト', 'マイルストーン', 'イテレーション', '一覧']) {
    await page.keyboard.press('ArrowRight')
    await expect(views.getByRole('button', { name, exact: true })).toBeFocused()
  }
  await expect(list).toBeFocused()
  await page.keyboard.press('Enter')
  await expect(list).toHaveAttribute('aria-pressed', 'true')
  await expect(list).toBeInViewport({ ratio: 1 })
  await expect(add).toBeInViewport({ ratio: 1 })
  const available = await page.evaluate(() => document.documentElement.getBoundingClientRect().width)
  expect(await add.evaluate((button) => button.getBoundingClientRect().right)).toBeLessThanOrEqual(available)
  expect(await pageScrollsSideways(page)).toBe(false)
})
