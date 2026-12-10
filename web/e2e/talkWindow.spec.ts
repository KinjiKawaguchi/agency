import { mkdirSync } from 'node:fs'
import { expect, test, type Page } from '@playwright/test'
import { enrolBrowser, resetNode, screenshot, showFirstRequest } from './helpers'

// The talk window on a real page: where it stands against the bar of the inbox's sign buttons and the page beside it, which a test without a layout cannot say. The screenshots are kept
// with the screens' (e2e-screenshots) so that a reviewer sees the window's states.
const DIRECTORY = 'e2e-screenshots'
const KEY = 'agency.talk.window.alice'
const LEAD = { org: 'acme', team: 'app', talkWith: 'lead' }
const WIDE = { width: 1280, height: 800 }
const PHONE = { width: 390, height: 844 }

test.beforeAll(() => mkdirSync(DIRECTORY, { recursive: true }))

/** Gives every request a long thread, so that the box to decide is read past and the bar that keeps deciding in reach is drawn. */
async function withLongThread(page: Page): Promise<void> {
  await page.route('**/api/orgs/*/teams/*/view', async (route) => {
    const response = await route.fetch()
    const body = (await response.json()) as { view: { requests: Array<{ thread?: unknown[] }> } }
    const long = Array.from({ length: 40 }, (_, index) => ({ from: index % 2 === 0 ? 'owner' : 'lead', ...(index % 2 === 0 ? { by: 'owner' } : {}), text: `Post ${index + 1}`, at: `2026-11-24T12:${String(index).padStart(2, '0')}:00Z` }))
    await route.fulfill({ response, json: { ...body, view: { ...body.view, requests: body.view.requests.map((request) => ({ ...request, thread: long })) } } })
  })
}

/** What the window was left as, before the page loads. */
async function keptAs(page: Page, state: object): Promise<void> {
  await page.addInitScript(([key, value]) => window.localStorage.setItem(key as string, value as string), [KEY, JSON.stringify(state)])
}

async function start(page: Page, request: Parameters<typeof resetNode>[0], size: { width: number; height: number }, state: object, theme = 'light'): Promise<void> {
  await resetNode(request, { conversations: true, conversationUnread: true, unreadCounts: { lead: 3, 'swe-1': 2 } })
  await enrolBrowser(page, request)
  await withLongThread(page)
  await keptAs(page, state)
  await page.setViewportSize(size)
  await page.goto(`/desk?theme=${theme}`)
}

/** Reads past the box to decide, so that the bar of the sign buttons is drawn at the foot of the page. */
async function readPastTheBox(page: Page): Promise<void> {
  await showFirstRequest(page)
  const open = await page.locator('article.inbox-item').first().boundingBox()
  await page.mouse.move(open === null ? 300 : open.x + open.width / 2, open === null ? 300 : Math.min(open.y + open.height / 2, 300))
  await page.mouse.wheel(0, 1800)
  await expect(page.locator('.inbox-bar')).toBeVisible()
}

const boxOf = async (page: Page, selector: string) => {
  const box = await page.locator(selector).first().boundingBox()
  expect(box, selector).not.toBeNull()
  return box as NonNullable<typeof box>
}

test('floats over the page above the bar of the sign buttons, and cannot be dragged onto it', async ({ page, request }) => {
  await start(page, request, WIDE, { layout: 'floating', presence: 'open', place: LEAD, position: null })
  await expect(page.locator('.tw-window')).toBeVisible()
  await readPastTheBox(page)
  await expect.poll(async () => (await boxOf(page, '.inbox-bar')).y - ((await boxOf(page, '.tw-window')).y + (await boxOf(page, '.tw-window')).height)).toBeGreaterThanOrEqual(0)
  await screenshot(page, { path: `${DIRECTORY}/talk-window-floating-light-desktop.png`, animations: 'disabled' })
  // Let go as low as the screen goes: it stays above the bar.
  const head = await boxOf(page, '.tw-head')
  await page.mouse.move(head.x + head.width / 2, head.y + 8)
  await page.mouse.down()
  await page.mouse.move(head.x + head.width / 2, WIDE.height - 2, { steps: 6 })
  await page.mouse.up()
  const bar = await boxOf(page, '.inbox-bar')
  const window = await boxOf(page, '.tw-window')
  expect(window.y + window.height).toBeLessThanOrEqual(bar.y)
  // The sign buttons are all there to be pressed: nothing of the window is on them.
  for (const button of await page.locator('.inbox-bar button').all()) {
    const at = await button.boundingBox()
    expect(at).not.toBeNull()
    expect((at as NonNullable<typeof at>).y).toBeGreaterThanOrEqual(window.y + window.height)
  }
})

test('docks at the right edge, and the page is narrower by the room it takes and goes under none of it', async ({ page, request }) => {
  await start(page, request, WIDE, { layout: 'docked', presence: 'open', place: LEAD, position: null }, 'dark')
  await expect(page.locator('.tw-window.is-docked')).toBeVisible()
  const window = await boxOf(page, '.tw-window')
  expect(window.x + window.width).toBeCloseTo(WIDE.width, 0)
  expect(window.y).toBe(0)
  expect(window.height).toBeCloseTo(WIDE.height, 0)
  const body = await boxOf(page, '.shell-body')
  expect(body.x + body.width).toBeLessThanOrEqual(window.x + 1)
  await screenshot(page, { path: `${DIRECTORY}/talk-window-docked-dark-desktop.png`, animations: 'disabled' })
})

test('is a tab at the bottom right that names the agent and counts its new replies, and a window that is only the choice', async ({ page, request }) => {
  await start(page, request, WIDE, { layout: 'floating', presence: 'minimized', place: LEAD, position: null })
  const pill = page.locator('.tw-pill')
  await expect(pill).toContainText('Lead')
  await expect(pill.locator('.tw-count')).toHaveText('3')
  await screenshot(page, { path: `${DIRECTORY}/talk-window-tab-light-desktop.png`, animations: 'disabled' })
  await pill.click()
  await page.locator('.tw-who').click()
  await expect(page.getByRole('heading', { name: 'Choose a conversation' })).toBeVisible()
  // The choice starts at its top, whatever the conversation it was opened from had been scrolled to.
  expect(await page.locator('.tw-body').evaluate((body) => body.scrollTop)).toBe(0)
  await screenshot(page, { path: `${DIRECTORY}/talk-window-choose-light-desktop.png`, animations: 'disabled' })
})

test('on a phone is a tab above the bars, and opens as a sheet from below, 76% high, over the bar of the entries', async ({ page, request }) => {
  await start(page, request, PHONE, { layout: 'floating', presence: 'minimized', place: LEAD, position: null })
  await readPastTheBox(page)
  const pill = await boxOf(page, '.tw-pill')
  const bar = await boxOf(page, '.inbox-bar')
  expect(pill.y + pill.height).toBeLessThanOrEqual(bar.y)
  await screenshot(page, { path: `${DIRECTORY}/talk-window-tab-light-phone.png`, animations: 'disabled' })
  // The tab may stand over the end of a row of the page: the part of the row that is not under it still takes a tap.
  const row = page.locator('summary', { hasText: 'Read the document' })
  const rowBox = await boxOf(page, 'summary:has-text("Read the document")')
  await row.scrollIntoViewIfNeeded()
  const covered = await page.evaluate(([x, y]) => document.elementFromPoint(x as number, y as number)?.closest('.tw-pill') !== null, [pill.x + 4, pill.y + pill.height / 2])
  expect(covered).toBe(true)
  const beside = await boxOf(page, 'summary:has-text("Read the document")')
  await page.mouse.click(rowBox.x + 12, beside.y + beside.height / 2)
  await expect(page.locator('details:has(> summary:has-text("Read the document"))')).toHaveAttribute('open', '')
  await page.locator('.tw-pill').click()
  const rail = await boxOf(page, '.rail')
  // The sheet rises into place: it is measured once it is there.
  await expect.poll(async () => (await boxOf(page, '.tw-sheet')).y + (await boxOf(page, '.tw-sheet')).height).toBeCloseTo(rail.y, 0)
  expect((await boxOf(page, '.tw-sheet')).height).toBeCloseTo(PHONE.height * 0.76, 0)
  await expect(page.locator('.tw-window')).toHaveCount(0)
  await screenshot(page, { path: `${DIRECTORY}/talk-window-sheet-light-phone.png`, animations: 'disabled' })
})

test('keeps its conversation over a page change and is not on the talk page', async ({ page, request }) => {
  await start(page, request, WIDE, { layout: 'floating', presence: 'open', place: LEAD, position: null })
  await expect(page.getByRole('textbox', { name: 'Message to Lead' })).toBeVisible()
  await page.getByRole('link', { name: 'Settings' }).first().click()
  await expect(page.getByRole('textbox', { name: 'Message to Lead' })).toBeVisible()
  await page.getByRole('link', { name: 'Talk' }).first().click()
  await expect(page.locator('.tw-window')).toHaveCount(0)
  await page.getByRole('link', { name: 'Inbox' }).first().click()
  await expect(page.getByRole('textbox', { name: 'Message to Lead' })).toBeVisible()
})
