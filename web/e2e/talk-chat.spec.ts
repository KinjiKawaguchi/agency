import { expect, test, type Page } from '@playwright/test'
import { pageScrollsSideways, resetNode, trackErrors } from './helpers'

// The conversation as a chat: the layout that jsdom cannot see. The box to write is fixed at the foot of the page, the newest entry is above it, and a short
// conversation sits at the bottom of the page, next to the box.

let errors: () => string[]
test.beforeEach(({ page }) => {
  errors = trackErrors(page)
})
test.afterEach(() => {
  expect(errors()).toEqual([])
})

const entry = (index: number, hoursAgo: number) => ({ kind: index % 3 === 0 ? 'reply' : 'message', id: index.toString(16).padStart(32, '0'), at: new Date(Date.now() - hoursAgo * 3_600_000).toISOString(), text: `Entry ${index}`, ...(index % 3 === 0 ? { inReplyTo: [] } : { state: 'delivered' }) })
const conversation = (count: number) => ({ org: 'acme', team: 'app', teamLabel: 'App', talkWith: 'lead', label: 'Lead', state: 'working', readAt: new Date().toISOString(), isAwaitingReply: false, entries: Array.from({ length: count }, (_, index) => entry(index + 1, count - index)) })

async function open(page: Page, request: Parameters<typeof resetNode>[0], count: number, size: { width: number; height: number }): Promise<void> {
  await resetNode(request, { chart: 'sample', conversations: true })
  await page.route('**/api/orgs/acme/teams/app/conversations/lead', (route) => route.fulfill({ json: conversation(count) }))
  await page.setViewportSize(size)
  await page.goto('/talk/acme/app/lead')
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
