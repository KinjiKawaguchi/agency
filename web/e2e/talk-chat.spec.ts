import { mkdirSync } from 'node:fs'
import { expect, test, type Page } from '@playwright/test'
import { pageScrollsSideways, resetNode, screenshot, trackErrors } from './helpers'

// The conversation as a chat: the layout that jsdom cannot see. The head is fixed at the top and the box to write at the foot of the page, the newest entry is above the
// box, and a short conversation sits at the bottom of the page, next to it.

const DIRECTORY = 'e2e-screenshots'

let errors: () => string[]
test.beforeEach(({ page }) => {
  mkdirSync(DIRECTORY, { recursive: true })
  errors = trackErrors(page)
})
test.afterEach(() => {
  expect(errors()).toEqual([])
})

const entry = (index: number, hoursAgo: number) => ({ kind: index % 3 === 0 ? 'reply' : 'message', id: index.toString(16).padStart(32, '0'), at: new Date(Date.now() - hoursAgo * 3_600_000).toISOString(), text: `Entry ${index}`, ...(index % 3 === 0 ? { inReplyTo: [] } : { state: 'delivered' }) })
const conversation = (count: number) => ({ org: 'acme', team: 'app', teamLabel: 'App', talkWith: 'lead', label: 'Lead', state: 'working', readAt: new Date().toISOString(), isAwaitingReply: false, entries: Array.from({ length: count }, (_, index) => entry(index + 1, count - index)) })

async function open(page: Page, request: Parameters<typeof resetNode>[0], count: number, size: { width: number; height: number }, theme = 'light'): Promise<void> {
  await resetNode(request, { chart: 'sample', conversations: true })
  await page.route('**/api/orgs/acme/teams/app/conversations/lead', (route) => route.fulfill({ json: conversation(count) }))
  await page.setViewportSize(size)
  await page.goto(`/talk/acme/app/lead?theme=${theme}`)
  await expect(page.getByRole('list', { name: 'Conversation with Lead' })).toBeVisible()
}

const boxes = (page: Page) =>
  page.evaluate(() => {
    const rect = (selector: string, which: 'first' | 'last' = 'first') => {
      const all = [...document.querySelectorAll(selector)]
      const node = which === 'first' ? all[0] : all[all.length - 1]
      const box = (node as HTMLElement).getBoundingClientRect()
      return { top: box.top, bottom: box.bottom }
    }
    // On a wide screen the conversation's own pane scrolls; on a phone, the page.
    const detail = document.querySelector('.talk-detail') as HTMLElement
    const scroller = getComputedStyle(detail).overflowY === 'auto' ? detail : (document.scrollingElement as HTMLElement)
    return { dock: rect('.talk-dock'), lastItem: rect('.talk-thread > li', 'last'), thread: rect('.talk-thread'), head: rect('.talk-head'), viewport: window.innerHeight, foot: ((rail) => (rail !== null && getComputedStyle(rail).position === 'fixed' ? rail.getBoundingClientRect().top : window.innerHeight))(document.querySelector('[data-slot="sidebar"]')), scrolled: scroller.scrollTop, max: scroller.scrollHeight - scroller.clientHeight }
  })

for (const size of [{ width: 1280, height: 800 }, { width: 390, height: 700 }]) {
  test(`keeps the box to write at the foot of the screen and the newest entry above it, at ${size.width} px wide`, async ({ page, request }) => {
    await open(page, request, 40, size)
    // Opened, the page is at its end: the newest entry is in view and the box is below it.
    await expect.poll(async () => (await boxes(page)).scrolled).toBeGreaterThan(0)
    // The replies are drawn by the Markdown renderer once its code has come, and the page grows then: the newest entry is still in view when it has.
    await page.waitForFunction(() => document.querySelectorAll('.talk-reply p').length > 0)
    await page.waitForTimeout(300)
    let at = await boxes(page)
    expect(at.max - at.scrolled).toBeLessThanOrEqual(1)
    expect(at.dock.bottom).toBeLessThanOrEqual(at.foot + 1)
    expect(at.lastItem.bottom).toBeLessThanOrEqual(at.dock.top + 1)
    // Scrolled to the top the box is still on screen, stuck at the foot.
    await page.evaluate(() => {
      window.scrollTo(0, 0)
      document.querySelector('.talk-detail')?.scrollTo(0, 0)
    })
    at = await boxes(page)
    // The box is stuck at the foot of the screen, or on the main menu's bar where that stands at the foot.
    expect(at.dock.bottom).toBeCloseTo(at.foot, 0)
    expect(await pageScrollsSideways(page)).toBe(false)
  })
}

test('puts a short conversation at the bottom of the page, next to the box, with its head at the top', async ({ page, request }) => {
  await open(page, request, 2, { width: 1280, height: 900 })
  const at = await boxes(page)
  expect(at.thread.bottom).toBeGreaterThan(at.dock.top - 24)
  // Between the head and the thread is the room a short conversation leaves: the thread did not follow the head up.
  expect(at.thread.top - at.head.bottom).toBeGreaterThan(100)
  expect(at.scrolled).toBe(0)
})

test('keeps the last entry above the box when a long reply is typed into it', async ({ page, request }) => {
  await open(page, request, 40, { width: 390, height: 700 })
  await page.getByRole('textbox', { name: 'Message to Lead' }).fill('a\nb\nc\nd\ne\nf')
  const at = await boxes(page)
  expect(at.dock.bottom).toBeLessThanOrEqual(at.foot + 1)
})

/** Scrolls what scrolls the conversation, the pane or the page, to a part of its way. */
const scrollTo = (page: Page, part: number) =>
  page.evaluate((part) => {
    const detail = document.querySelector('.talk-detail') as HTMLElement
    const scroller = getComputedStyle(detail).overflowY === 'auto' ? detail : (document.scrollingElement as HTMLElement)
    scroller.scrollTop = (scroller.scrollHeight - scroller.clientHeight) * part
  }, part)

/** The head against what is around it: where it should stand, how many entries are behind it, and whether anything but the head, and the way back in its row, is met on its face. */
const headOf = (page: Page) =>
  page.evaluate(() => {
    const head = document.querySelector('.talk-head') as HTMLElement
    const detail = document.querySelector('.talk-detail') as HTMLElement
    const box = head.getBoundingClientRect()
    const met = [0.02, 0.25, 0.5, 0.75, 0.98].flatMap((across) => [0.1, 0.5, 0.9].map((down) => document.elementFromPoint(box.left + box.width * across, box.top + box.height * down)))
    return {
      top: box.top,
      bottom: box.bottom,
      shouldBeAt: getComputedStyle(detail).overflowY === 'auto' ? detail.getBoundingClientRect().top : 0,
      ground: getComputedStyle(head).backgroundColor,
      behind: [...document.querySelectorAll('.talk-thread > .talk-item')].filter((one) => one.getBoundingClientRect().top < box.bottom && one.getBoundingClientRect().bottom > box.top).length,
      isAloneOnItsFace: met.every((one) => one?.closest('.talk-head, .talk-back, .talk-whole') != null),
    }
  })

for (const theme of ['light', 'dark'] as const) {
  for (const size of [{ width: 1280, height: 800 }, { width: 390, height: 700 }]) {
    test(`keeps the head at the top while the entries scroll under it, in ${theme} at ${size.width} px wide`, async ({ page, request }) => {
      await open(page, request, 40, size, theme)
      await page.getByRole('button', { name: 'Show the 32 earlier entries' }).click()
      await page.waitForFunction(() => document.querySelectorAll('.talk-reply .md p').length === 13)
      await scrollTo(page, 0.5)
      await screenshot(page, { path: `${DIRECTORY}/talk-head-stays-${theme}-${size.width}.png`, animations: 'disabled' })
      const head = await headOf(page)
      expect(head.top).toBeCloseTo(head.shouldBeAt, 0)
      // Entries are behind it, and nothing of them is seen or pressed through it.
      expect(head.behind).toBeGreaterThan(0)
      expect(head.isAloneOnItsFace).toBe(true)
      expect(head.ground).toMatch(/^rgb\(/)
    })
  }
}

for (const size of [{ width: 1280, height: 800 }, { width: 390, height: 700 }]) {
  test(`goes to an entry below the head, not behind it, at ${size.width} px wide`, async ({ page, request }) => {
    await open(page, request, 40, size)
    await page.getByRole('button', { name: 'Go to the first entry' }).click()
    const entries = page.locator('.talk-thread > .talk-item')
    await expect(entries).toHaveCount(40)
    await expect(entries.first()).toBeInViewport({ ratio: 1 })
    expect((await boxes(page)).thread.top).toBeGreaterThanOrEqual((await headOf(page)).bottom)
    // An entry above the ones in sight, as the way to a message that was not sent goes to it.
    await scrollTo(page, 1)
    await entries.nth(9).evaluate((entry) => entry.scrollIntoView({ block: 'nearest' }))
    const top = await entries.nth(9).evaluate((entry) => entry.getBoundingClientRect().top)
    const { bottom } = await headOf(page)
    expect(top).toBeGreaterThanOrEqual(bottom)
    expect(top - bottom).toBeLessThan(24)
  })
}

test('keeps the way back to the list in the row of the head on a phone, before the conversation is read too', async ({ page, request }) => {
  await open(page, request, 40, { width: 390, height: 700 })
  await page.getByRole('button', { name: 'Show the 32 earlier entries' }).click()
  await scrollTo(page, 0.5)
  const back = page.locator('.talk-back')
  const place = async () => {
    const box = await back.boundingBox()
    if (box === null) throw new Error('the way back is not drawn')
    return box
  }
  const head = await headOf(page)
  const at = await place()
  // In the middle of the head's height.
  expect(at.y + at.height / 2).toBeCloseTo((head.top + head.bottom) / 2, 0)
  expect(at.height).toBe(44)
  // It is beside the face, and not over it.
  const face = await page.locator('.talk-head > :first-child').boundingBox()
  expect(at.x + at.width).toBeLessThanOrEqual(face?.x ?? 0)
  expect(await pageScrollsSideways(page)).toBe(false)
  await back.click()
  await expect(page.getByRole('list', { name: 'Agents' })).toBeVisible()

  // The way back stands in one place: before there is a head, with the head drawn from what the list says of the agent, and with the conversation read.
  let letListThrough = (): void => undefined
  const heldList = new Promise<void>((resolve) => (letListThrough = resolve))
  await page.route('**/api/conversations', async (route) => {
    await heldList
    await route.continue()
  })
  let letThrough = (): void => undefined
  const held = new Promise<void>((resolve) => (letThrough = resolve))
  await page.route('**/api/orgs/acme/teams/app/conversations/lead', async (route) => {
    await held
    await route.fulfill({ json: conversation(2) })
  })
  await page.goto('/talk/acme/app/lead')
  // It stands above the page, and comes by a read of its own.
  await expect(page.locator('.device-notice')).toBeVisible()
  await expect(back).toBeVisible()
  await expect(page.locator('.talk-head')).toHaveCount(0)
  const before = await place()
  letListThrough()
  await expect(page.locator('.talk-head')).toBeVisible()
  await expect(page.locator('.talk-thread')).toHaveCount(0)
  const bubbles = page.locator('.talk-shape .skeleton')
  await expect(bubbles).toHaveCount(5)
  expect(await bubbles.evaluateAll((rows) => rows.map((row) => {
    const bubble = row.getBoundingClientRect()
    const lines = row.parentElement!.getBoundingClientRect()
    if (Math.abs(bubble.left - lines.left) < 1) return 'left'
    if (Math.abs(bubble.right - lines.right) < 1) return 'right'
    return 'middle'
  }))).toEqual(['right', 'left', 'left', 'right', 'left'])
  const loadingComposer = page.locator('.talk-dock[inert]')
  const hint = loadingComposer.locator('.write-field')
  await expect(hint).toBeVisible()
  expect(await hint.evaluate((element) => {
    const reference = document.createElement('span')
    reference.style.color = 'var(--ink-3)'
    element.append(reference)
    const same = getComputedStyle(element).color === getComputedStyle(reference).color
    reference.remove()
    return same
  })).toBe(true)
  await expect(loadingComposer.locator('button')).toHaveCount(2)
  for (const button of await loadingComposer.locator('button').all()) await expect(button).toBeDisabled()
  expect(await place()).toEqual(before)
  letThrough()
  await expect(page.locator('.talk-thread')).toBeVisible()
  expect(await place()).toEqual(before)
  // One row for both, with nothing scrolled.
  const stood = await headOf(page)
  expect((stood.top + stood.bottom) / 2).toBeCloseTo(before.y + before.height / 2, 0)
})

test('a chat that could not be read keeps its box with both buttons, and none of it can be pressed', async ({ page, request }) => {
  await resetNode(request, { conversations: true })
  await page.route('**/api/orgs/acme/teams/app/conversations/lead**', (route) => route.fulfill({ status: 422, json: { error: 'The read was refused.' } }))
  await page.goto('/talk/acme/app/lead')
  await expect(page.getByRole('alert')).toBeVisible()
  const buttons = page.locator('.talk-dock[inert] button')
  await expect(buttons).toHaveCount(2)
  for (const button of await buttons.all()) await expect(button).toBeDisabled()
})
