import { mkdirSync } from 'node:fs'
import { expect, test, type Page } from '@playwright/test'
import { enrolBrowser, resetNode, screenshot, showFirstRequest, openComments } from './helpers'
import { withStandInRecognition } from './standInRecognition'

// The talk window on a real page: where it stands against the inbox's box to comment and the page beside it, which a test without a layout cannot say. The screenshots are kept
// with the screens' (e2e-screenshots) so that a reviewer sees the window's states.
const DIRECTORY = 'e2e-screenshots'
const KEY = 'agency.talk.window.alice'
const LEAD = { org: 'acme', team: 'app', talkWith: 'lead' }
const WIDE = { width: 1280, height: 800 }
/** Where a comment is written, at the foot of the comments. */
const FOOT = '.page-drawer-foot'
const PHONE = { width: 390, height: 844 }

test.beforeAll(() => mkdirSync(DIRECTORY, { recursive: true }))

/** Gives every request a long thread, so that its comments are longer than the page. */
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
  // Two of these open the settings, whose first page asks the browser's speech recognition.
  await withStandInRecognition(page)
  await page.setViewportSize(size)
  await page.goto(`/desk?theme=${theme}`)
}

/** Opens the comments of the first request, whose box to write one stands at the foot of the page. */
async function openCommentBox(page: Page): Promise<void> {
  await showFirstRequest(page)
  await openComments(page)
  await expect(page.locator(FOOT)).toBeVisible()
}

const boxOf = async (page: Page, selector: string) => {
  const element = page.locator(selector).first()
  await element.evaluate(async (node) => {
    await Promise.allSettled(node.getAnimations().map((motion) => motion.finished))
  })
  const box = await element.boundingBox()
  expect(box, selector).not.toBeNull()
  return box as NonNullable<typeof box>
}

test('floats over the page above the box to comment, and cannot be dragged onto it', async ({ page, request }) => {
  await start(page, request, WIDE, { layout: 'floating', presence: 'open', place: LEAD, position: null })
  await expect(page.locator('.tw-window')).toBeVisible()
  await openCommentBox(page)
  await expect.poll(async () => (await boxOf(page, FOOT)).y - ((await boxOf(page, '.tw-window')).y + (await boxOf(page, '.tw-window')).height)).toBeGreaterThanOrEqual(0)
  await screenshot(page, { path: `${DIRECTORY}/talk-window-floating-light-desktop.png`, animations: 'disabled' })
  // Let go as low as the screen goes: it stays above the box.
  const head = await boxOf(page, '.tw-head')
  await page.mouse.move(head.x + head.width / 2, head.y + 8)
  await page.mouse.down()
  await page.mouse.move(head.x + head.width / 2, WIDE.height - 2, { steps: 6 })
  await page.mouse.up()
  const foot = await boxOf(page, FOOT)
  const window = await boxOf(page, '.tw-window')
  expect(window.y + window.height).toBeLessThanOrEqual(foot.y)
  // The buttons of the box are all there to be pressed: nothing of the window is on them.
  for (const button of await page.locator(`${FOOT} button`).all()) {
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
  expect(window.width).toBe(360)
  expect(window.y).toBe(0)
  expect(window.height).toBeCloseTo(WIDE.height, 0)
  const body = await boxOf(page, '.shell-body')
  expect(body.x + body.width).toBeLessThanOrEqual(window.x + 1)
  await screenshot(page, { path: `${DIRECTORY}/talk-window-docked-dark-desktop.png`, animations: 'disabled' })
})

test('minimizes in place to its head, as wide and where its top was, which names the agent and counts its new replies, and opens again at the same size', async ({ page, request }) => {
  // Found minimized: nothing of the conversation was on the screen, so its new replies are still counted.
  await start(page, request, WIDE, { layout: 'floating', presence: 'minimized', place: LEAD, position: { right: 160, bottom: 120 }, size: { width: 420, height: 480 } })
  const window = page.locator('.tw-window')
  await expect(window).toHaveClass(/is-minimized/)
  await expect(window.locator('.tw-count')).toHaveText('3')
  // The tab at the bottom right is the closed window's, not the minimized one's.
  await expect(page.locator('.tw-pill')).toHaveCount(0)
  const head = await boxOf(page, '.tw-window')
  expect(head.height).toBeLessThan(80)
  await screenshot(page, { path: `${DIRECTORY}/talk-window-minimized-light-desktop.png`, animations: 'disabled' })
  await window.getByRole('button', { name: 'Expand' }).click()
  await expect(window).not.toHaveClass(/is-minimized/)
  const open = await boxOf(page, '.tw-window')
  expect(open.width).toBeCloseTo(420, 0)
  expect(open.height).toBeCloseTo(480, 0)
  // The head was where the open window's top is, as wide.
  expect(head.x).toBeCloseTo(open.x, 0)
  expect(head.y).toBeCloseTo(open.y, 0)
  expect(head.width).toBeCloseTo(open.width, 0)
  await screenshot(page, { path: `${DIRECTORY}/talk-window-floating-resized-light-desktop.png`, animations: 'disabled' })
  // Minimized from the head and opened again from its name, it is where it was and as big.
  await window.getByRole('button', { name: 'Minimize' }).click()
  const again = await boxOf(page, '.tw-window')
  expect([again.x, again.y, again.width]).toEqual([head.x, head.y, head.width])
  await window.getByRole('button', { name: /^Lead/ }).click()
  await expect(window).not.toHaveClass(/is-minimized/)
  expect(await boxOf(page, '.tw-window')).toEqual(open)
  await page.locator('.tw-who').click()
  await expect(page.getByRole('heading', { name: 'Choose a conversation' })).toBeVisible()
  // The choice starts at its top, whatever the conversation it was opened from had been scrolled to.
  expect(await page.locator('.tw-body').evaluate((body) => body.scrollTop)).toBe(0)
  await screenshot(page, { path: `${DIRECTORY}/talk-window-choose-light-desktop.png`, animations: 'disabled' })
  await window.getByRole('button', { name: 'Close' }).click()
  await expect(page.locator('.tw-pill')).toHaveText('Talk')
  await screenshot(page, { path: `${DIRECTORY}/talk-window-tab-light-desktop.png`, animations: 'disabled' })
})

test('is made bigger by dragging a corner and smaller by an edge or the arrow keys, within its least size, and keeps the size over a page change', async ({ page, request }) => {
  await start(page, request, WIDE, { layout: 'floating', presence: 'open', place: LEAD, position: null })
  await expect(page.locator('.tw-window')).toBeVisible()
  const before = await boxOf(page, '.tw-window')
  const corner = await boxOf(page, '.tw-resize-nw')
  await page.mouse.move(corner.x + corner.width / 2, corner.y + corner.height / 2)
  await page.mouse.down()
  await page.mouse.move(corner.x + corner.width / 2 - 140, corner.y + corner.height / 2 - 120, { steps: 8 })
  await screenshot(page, { path: `${DIRECTORY}/talk-window-resizing-light-desktop.png`, animations: 'disabled' })
  await page.mouse.up()
  const bigger = await boxOf(page, '.tw-window')
  expect(bigger.width).toBeCloseTo(before.width + 140, 0)
  expect(bigger.height).toBeCloseTo(before.height + 120, 0)
  // The corner across from the one held stays where it was.
  expect(bigger.x + bigger.width).toBeCloseTo(before.x + before.width, 0)
  expect(bigger.y + bigger.height).toBeCloseTo(before.y + before.height, 0)
  // Dragged far in, an edge stops at the least width.
  const side = await boxOf(page, '.tw-resize-w')
  await page.mouse.move(side.x + side.width / 2, side.y + side.height / 2)
  await page.mouse.down()
  await page.mouse.move(side.x + 900, side.y + side.height / 2, { steps: 8 })
  await page.mouse.up()
  expect((await boxOf(page, '.tw-window')).width).toBeCloseTo(300, 0)
  // With the keyboard: the left side takes the arrow keys.
  await page.locator('.tw-resize-w').focus()
  await page.keyboard.press('ArrowLeft')
  await page.keyboard.press('ArrowLeft')
  expect((await boxOf(page, '.tw-window')).width).toBeCloseTo(332, 0)
  // Kept for the account in the browser: another page finds it as big.
  await page.getByRole('link', { name: 'Settings' }).first().click()
  await expect(page.getByRole('heading', { level: 1, name: 'Settings' })).toBeVisible()
  expect((await boxOf(page, '.tw-window')).width).toBeCloseTo(332, 0)
  expect((await boxOf(page, '.tw-window')).height).toBeCloseTo(before.height + 120, 0)
})

test('docks when its head is let go at the right edge, showing where it goes while held, and floats again when the head is taken away', async ({ page, request }) => {
  await start(page, request, WIDE, { layout: 'floating', presence: 'open', place: LEAD, position: { right: 400, bottom: 120 } })
  await expect(page.locator('.tw-window.is-floating')).toBeVisible()
  const head = await boxOf(page, '.tw-head')
  await page.mouse.move(head.x + head.width / 2, head.y + head.height / 2)
  await page.mouse.down()
  await page.mouse.move(WIDE.width - 4, head.y + head.height / 2, { steps: 10 })
  await expect(page.locator('.tw-dock-target')).toBeVisible()
  await screenshot(page, { path: `${DIRECTORY}/talk-window-dock-target-light-desktop.png`, animations: 'disabled' })
  await page.mouse.up()
  await expect(page.locator('.tw-dock-target')).toHaveCount(0)
  await expect(page.locator('.tw-window.is-docked')).toBeVisible()
  const docked = await boxOf(page, '.tw-window')
  expect(docked.x + docked.width).toBeCloseTo(WIDE.width, 0)
  expect(docked.height).toBeCloseTo(WIDE.height, 0)
  expect((await boxOf(page, '.shell-body')).x + (await boxOf(page, '.shell-body')).width).toBeLessThanOrEqual(docked.x + 1)
  // Taken from the side by its head, it floats where it is let go.
  const dockedHead = await boxOf(page, '.tw-head')
  await page.mouse.move(dockedHead.x + 60, dockedHead.y + dockedHead.height / 2)
  await page.mouse.down()
  await page.mouse.move(500, 300, { steps: 10 })
  await page.mouse.up()
  await expect(page.locator('.tw-window.is-floating')).toBeVisible()
  const floating = await boxOf(page, '.tw-window')
  expect(floating.x).toBeLessThan(500)
  expect(floating.x + floating.width).toBeGreaterThan(500)
  expect(floating.y).toBeLessThanOrEqual(300)
  await expect(page.locator('html')).not.toHaveAttribute('data-talk-docked', '')
})

test('on a phone is a head above the box to comment and the bar of the entries when minimized, and opens as a sheet from below, 86% of the available height, over the bar of the entries', async ({ page, request }) => {
  await start(page, request, PHONE, { layout: 'floating', presence: 'minimized', place: LEAD, position: null })
  await openCommentBox(page)
  const over = await boxOf(page, '.tw-sheet.is-minimized')
  const foot = await boxOf(page, FOOT)
  expect(over.y + over.height).toBeLessThanOrEqual(foot.y)
  await screenshot(page, { path: `${DIRECTORY}/talk-window-minimized-light-phone.png`, animations: 'disabled' })
  await page.getByRole('complementary', { name: 'Comments' }).getByRole('button', { name: 'Close' }).click()
  await expect.poll(async () => (await boxOf(page, '.tw-sheet.is-minimized')).y).toBeGreaterThan(over.y)
  const pill = await boxOf(page, '.tw-sheet.is-minimized')
  // What is written is made long enough to be read past, whatever the sample's length.
  await page.locator('.request-body').evaluate((body) => (body as HTMLElement).style.setProperty('padding-block', '900px'))
  // The tab may stand over the end of a row of the page: the part of the row that is not under it still takes a tap.
  const row = page.locator('summary', { hasText: 'Read the document' })
  await row.scrollIntoViewIfNeeded()
  // The row is brought level with the head, so that its end is under it.
  const level = await boxOf(page, 'summary:has-text("Read the document")')
  await page.evaluate((by) => document.querySelector('.request-scroll')?.scrollBy(0, by), level.y + level.height / 2 - (pill.y + pill.height / 2))
  const rowBox = await boxOf(page, 'summary:has-text("Read the document")')
  const covered = await page.evaluate(([x, y]) => document.elementFromPoint(x as number, y as number)?.closest('.tw-sheet') !== null, [pill.x + 4, rowBox.y + rowBox.height / 2])
  expect(covered).toBe(true)
  const beside = await boxOf(page, 'summary:has-text("Read the document")')
  await page.mouse.click(rowBox.x + 12, beside.y + beside.height / 2)
  await expect(page.locator('details:has(> summary:has-text("Read the document"))')).toHaveAttribute('open', '')
  await page.locator('.tw-sheet.is-minimized .tw-who').click()
  const rail = await boxOf(page, '[data-slot="sidebar"]')
  // The sheet rises into place: it is measured once it is there.
  await expect.poll(async () => (await boxOf(page, '.tw-sheet')).y + (await boxOf(page, '.tw-sheet')).height).toBeCloseTo(rail.y, 0)
  expect((await boxOf(page, '.tw-sheet')).height).toBeCloseTo(rail.y * 0.86, 0)
  await expect(page.locator('.tw-window')).toHaveCount(0)
  await screenshot(page, { path: `${DIRECTORY}/talk-window-sheet-light-phone.png`, animations: 'disabled' })
  const location = page.url()
  await page.mouse.click(rail.x + rail.width * 0.875, rail.y + rail.height / 2)
  await expect(page.locator('.tw-sheet.is-minimized')).toBeVisible()
  expect(page.url()).toBe(location)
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

test('the tab leaves a full-screen request clear, and returns at the usual size', async ({ page, request }) => {
  await start(page, request, WIDE, { presence: 'closed' })
  await showFirstRequest(page)
  const pill = page.locator('.tw-pill')
  await expect(pill).toBeVisible()
  expect(await boxOf(page, '.tw-frame')).toMatchObject({ width: 124, height: 44 })
  await page.getByRole('button', { name: 'Show this request in full screen' }).click()
  await expect(pill).toBeHidden()
  await page.keyboard.press('Escape')
  await expect(pill).toBeVisible()
})

test('the list docks and minimizes to a head inside the right corner', async ({ page, request }) => {
  await start(page, request, WIDE, { presence: 'closed' })
  await page.locator('.tw-pill').click()
  expect(await boxOf(page, '.tw-window')).toMatchObject({ width: 372, height: 540 })
  await page.getByRole('button', { name: 'Dock to the side' }).click()
  expect(await boxOf(page, '.tw-window')).toMatchObject({ width: 360, height: WIDE.height })
  await page.getByRole('button', { name: 'Minimize' }).click()
  expect(await boxOf(page, '.tw-window')).toEqual({ x: WIDE.width - 316, y: 16, width: 300, height: 56 })
})
