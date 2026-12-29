import { mkdirSync } from 'node:fs'
import { expect, test, type Locator, type Page } from '@playwright/test'
import { pageScrollsSideways, resetNode, screenshot, showFirstRequest, trackErrors } from './helpers'

// The card on the name of an agent or a person: what jsdom cannot see. It stands beside the name and never on it, it closes the ways it says, and it is whole in the window.

const DIRECTORY = 'e2e-screenshots'
const WIDE = { width: 1440, height: 900 }
const PHONE = { width: 390, height: 844 }
const TOP = { ref: 'app#1', title: 'New people find their way', status: 'inProgress', assignee: 'owner', priority: 'high', effectivePriority: 'high', children: { total: 2, done: 0 } }
const MIDDLE = { ref: 'app#3', title: 'Look again at the home screen', status: 'inProgress', assignee: 'frontend', effectivePriority: 'high', children: { total: 3, done: 1 } }
/** What the team's agent `lead` has on hand: three tasks under two that they are a part of, and one that is a part of none. */
const WORK = [
  { ref: 'app#13', title: 'Shorten the words on the home screen, and say in one line what the app is for', status: 'inProgress', assignee: 'lead', effectivePriority: 'high', parents: [MIDDLE, TOP] },
  { ref: 'app#14', title: 'Take the pictures again', status: 'next', assignee: 'lead', priority: 'medium', effectivePriority: 'medium', parents: [MIDDLE, TOP] },
  { ref: 'app#6', title: 'Mend the letter of an invitation', status: 'release', assignee: 'lead', priority: 'low', effectivePriority: 'low', parents: [TOP] },
  { ref: 'app#31', title: 'Read the help again', status: 'next', assignee: 'lead', priority: 'highest', effectivePriority: 'highest', blocked: { reason: 'external', since: '2026-11-23' } },
]

let errors: () => string[]
test.beforeEach(async ({ page, request }) => {
  mkdirSync(DIRECTORY, { recursive: true })
  errors = trackErrors(page)
  await resetNode(request, { chart: 'sample', conversations: true, tickets: true, timelines: true })
  await page.route('**/api/orgs/acme/teams/app/view', async (route) => {
    const team = await (await route.fetch()).json()
    const people = team.view.people.map((one: { id: string }) => (one.id === 'lead' ? { ...one, talkWith: 'lead' } : one))
    await route.fulfill({ json: { ...team, view: { ...team.view, people, work: WORK }, agentParties: [{ name: 'lead', id: 'app-lead' }, { name: 'backend', id: 'dev-lead' }] } })
  })
  await page.route('**/api/conversations', async (route) => {
    const list = await (await route.fetch()).json()
    await route.fulfill({ json: { ...list, agents: list.agents.map((one: { talkWith: string }) => (one.talkWith === 'lead' ? { ...one, orgAgent: 'app-lead' } : one)) } })
  })
})
test.afterEach(() => {
  expect(errors()).toEqual([])
})

const cardOf = (page: Page, name: string): Locator => page.getByRole('dialog', { name, exact: true })
const boxOf = async (part: Locator) => {
  const box = await part.boundingBox()
  if (box === null) throw new Error('it is not drawn')
  return box
}
const overlap = (one: Awaited<ReturnType<typeof boxOf>>, other: Awaited<ReturnType<typeof boxOf>>): boolean =>
  one.x < other.x + other.width && other.x < one.x + one.width && one.y < other.y + other.height && other.y < one.y + one.height
/** Everything that is read has come, and the card is as high as it gets. */
const settled = async (card: Locator): Promise<void> => {
  await expect(card.getByRole('link').first()).toBeVisible()
  await expect(card.locator('.skeleton')).toHaveCount(0)
  await expect.poll(() => card.evaluate((node) => node.getAnimations().length)).toBe(0)
}
const isWhole = async (page: Page, card: Locator): Promise<void> => {
  const box = await boxOf(card)
  const size = page.viewportSize() ?? WIDE
  expect(box.x).toBeGreaterThanOrEqual(0)
  expect(box.y).toBeGreaterThanOrEqual(0)
  expect(box.x + box.width).toBeLessThanOrEqual(size.width)
  expect(box.y + box.height).toBeLessThanOrEqual(size.height)
  // Nothing in it runs out at its side, a long title neither.
  expect(await card.evaluate((node) => node.scrollWidth - node.clientWidth)).toBe(0)
}

test('opens beside a chat when the pointer rests on it, stays while the pointer goes to it, and closes when the pointer leaves', async ({ page }) => {
  await page.setViewportSize(WIDE)
  await page.goto('/talk?theme=light')
  const row = page.getByRole('link', { name: 'Open the conversation with Lead' })
  await row.getByText('Lead', { exact: true }).hover()
  const card = cardOf(page, 'Lead')
  await settled(card)
  await expect(card.getByRole('list', { name: 'Place in the organization' })).toBeVisible()
  await expect(card.getByRole('heading', { name: /Timeline/ })).toBeVisible()
  await expect(card.getByRole('heading', { name: /Assigned tasks/ })).toBeVisible()
  await isWhole(page, card)
  expect(overlap(await boxOf(card), await boxOf(row.getByText('Lead', { exact: true })))).toBe(false)
  await screenshot(page, { path: `${DIRECTORY}/who-card-chat-list-wide-light.png`, animations: 'disabled' })
  await card.getByText('Assigned tasks').hover()
  await page.waitForTimeout(400)
  await expect(card).toBeVisible()
  await page.mouse.move(WIDE.width - 5, WIDE.height - 5)
  await expect(card).toBeHidden()
  // The row is still the row.
  await row.click()
  await expect(page).toHaveURL(/\/talk\/acme\/app\/lead/)
})

for (const one of [
  { name: 'wide', size: WIDE, theme: 'light' },
  { name: 'phone', size: PHONE, theme: 'dark' },
] as const) {
  test(`draws the way down to a task that is pressed, at ${one.name} width in ${one.theme}`, async ({ page }) => {
    await page.setViewportSize(one.size)
    await page.goto(`/talk/acme/app/lead?theme=${one.theme}`)
    await page.locator('.talk-head').getByRole('button', { name: 'Lead' }).click()
    const card = cardOf(page, 'Lead')
    await settled(card)
    const task = card.getByRole('button', { name: /Shorten the words on the home screen/ })
    const before = (await boxOf(task)).height
    await task.click()
    await expect(task).toContainText('app#13')
    // The whole title is there, over more than one line.
    expect((await boxOf(task)).height).toBeGreaterThan(before)
    await expect(card.locator('[data-on]')).toHaveCount(3)
    await isWhole(page, card)
    await screenshot(page, { path: `${DIRECTORY}/who-card-task-${one.name}-${one.theme}.png`, animations: 'disabled' })
  })
}

for (const one of [
  { name: 'wide', size: WIDE, theme: 'dark', lang: 'ja', title: '担当タスク' },
  { name: 'phone', size: PHONE, theme: 'light', lang: 'en', title: 'Assigned tasks' },
] as const) {
  test(`opens under the heading of a chat at a press, at ${one.name} width in ${one.theme}`, async ({ page }) => {
    await page.setViewportSize(one.size)
    await page.goto(`/talk/acme/app/lead?theme=${one.theme}&lang=${one.lang}`)
    const name = page.locator('.talk-head').getByRole('button', { name: 'Lead' })
    await name.click()
    const card = cardOf(page, 'Lead')
    await settled(card)
    await expect(card.getByRole('heading', { name: one.title })).toBeVisible()
    await isWhole(page, card)
    expect(overlap(await boxOf(card), await boxOf(page.locator('.talk-head-who')))).toBe(false)
    expect(await pageScrollsSideways(page)).toBe(false)
    await screenshot(page, { path: `${DIRECTORY}/who-card-chat-head-${one.name}-${one.theme}.png`, animations: 'disabled' })
    // It stays without the pointer, and the next press on the name closes it.
    await page.mouse.move(5, one.size.height - 5)
    await page.waitForTimeout(400)
    await expect(card).toBeVisible()
    await name.click()
    await expect(card).toBeHidden()
    // A press outside closes it too.
    await name.click()
    await expect(card).toBeVisible()
    await page.mouse.click(5, one.size.height / 2)
    await expect(card).toBeHidden()
  })
}

test('is reached by the keyboard, and Escape goes back to the name', async ({ page }) => {
  await page.setViewportSize(WIDE)
  await page.goto('/talk/acme/app/lead')
  const name = page.locator('.talk-head').getByRole('button', { name: 'Lead' })
  await name.focus()
  await page.keyboard.press('Enter')
  const card = cardOf(page, 'Lead')
  await expect(card).toBeFocused()
  await settled(card)
  await page.keyboard.press('Escape')
  await expect(card).toBeHidden()
  await expect(name).toBeFocused()
})

test('goes with the page it was on when a way on it is taken', async ({ page }) => {
  await page.setViewportSize(WIDE)
  await page.goto('/talk/acme/app/lead')
  await page.locator('.talk-head').getByRole('button', { name: 'Lead' }).click()
  const card = cardOf(page, 'Lead')
  await settled(card)
  await card.getByRole('link', { name: 'See in the org' }).click()
  await expect(page).toHaveURL(/\/org\/acme\/app\?.*person=app-lead/)
  await expect(card).toBeHidden()
})

for (const one of [
  { name: 'wide', size: WIDE, theme: 'light', lang: 'en' },
  { name: 'phone', size: PHONE, theme: 'dark', lang: 'ja' },
] as const) {
  test(`opens on who raised the open request, at ${one.name} width in ${one.theme}`, async ({ page }) => {
    await page.setViewportSize(one.size)
    await page.goto(`/desk?theme=${one.theme}&lang=${one.lang}`)
    await showFirstRequest(page)
    await page.getByRole('article').getByRole('button', { name: 'Lead', exact: true }).first().click()
    const card = cardOf(page, 'Lead')
    await settled(card)
    await isWhole(page, card)
    expect(await pageScrollsSideways(page)).toBe(false)
    await screenshot(page, { path: `${DIRECTORY}/who-card-request-${one.name}-${one.theme}.png`, animations: 'disabled' })
  })
}

for (const one of [
  { name: 'wide', size: WIDE, theme: 'light' },
  { name: 'phone', size: PHONE, theme: 'dark' },
] as const) {
  test(`opens on who answers for a unit, at ${one.name} width in ${one.theme}`, async ({ page }) => {
    await page.setViewportSize(one.size)
    await page.goto(`/org/acme/app?theme=${one.theme}`)
    await page.locator('.unit-answers').getByRole('button', { name: 'App lead' }).click()
    const card = cardOf(page, 'App lead')
    await settled(card)
    await isWhole(page, card)
    await screenshot(page, { path: `${DIRECTORY}/who-card-unit-${one.name}-${one.theme}.png`, animations: 'disabled' })
  })
}

test('stands beside a row of the org’s tree, and a press on the row opens the page', async ({ page }) => {
  await page.setViewportSize(WIDE)
  await page.goto('/org/acme/app?theme=dark&lang=ja')
  const row = page.locator('[data-person="app-lead"] .unit-person').first()
  await row.hover()
  const card = cardOf(page, 'App lead')
  await settled(card)
  await isWhole(page, card)
  expect(overlap(await boxOf(card), await boxOf(row.getByRole('button')))).toBe(false)
  await screenshot(page, { path: `${DIRECTORY}/who-card-tree-wide-dark.png`, animations: 'disabled' })
  await row.click()
  await expect(card).toBeHidden()
  await expect(page).toHaveURL(/person=app-lead/)
})

test('opens on the name in the inbox’s list, and a press on the row still opens the request', async ({ page }) => {
  await page.setViewportSize(WIDE)
  await page.goto('/desk?theme=light')
  const row = page.locator('.inbox').getByRole('option').filter({ hasText: 'Which database should the app use' })
  await row.locator('.participant-name').hover()
  const card = cardOf(page, 'Backend')
  await expect(card).toBeVisible()
  await screenshot(page, { path: `${DIRECTORY}/who-card-inbox-list-wide-light.png`, animations: 'disabled' })
  await row.locator('.participant-name').click()
  await expect(card).toBeHidden()
  await expect(row).toHaveAttribute('aria-selected', 'true')
})
