import { expect, test } from '@playwright/test'
import { resetNode, trackErrors } from './helpers'

// The read mark in a real browser, where the page really scrolls: it is sent once when the newest entry has been on the screen, and not while the end of the conversation is out of view
// (jsdom has no observer, so only here is it seen). The sentinel that waits for the end takes no room of its own.

let errors: () => string[]
test.beforeEach(({ page }) => {
  errors = trackErrors(page)
})
test.afterEach(() => {
  expect(errors()).toEqual([])
})

const entry = (index: number) => ({ kind: index % 3 === 0 ? 'reply' : 'message', id: index.toString(16).padStart(32, '0'), at: new Date(Date.now() - (60 - index) * 3_600_000).toISOString(), text: `Entry ${index}`, ...(index % 3 === 0 ? { inReplyTo: [] } : { state: 'delivered' }) })
const conversation = { org: 'acme', team: 'app', teamLabel: 'App', talkWith: 'lead', label: 'Lead', state: 'working', readAt: new Date().toISOString(), isAwaitingReply: false, entries: Array.from({ length: 40 }, (_, index) => entry(index + 1)) }
const NEWEST = (40).toString(16).padStart(32, '0')

for (const width of [390, 1280]) {
  test(`opens at the first new reply outside the last eight entries at ${width}px and waits to mark the end`, async ({ page, request }) => {
    await resetNode(request, { chart: 'sample', conversations: true, conversationUnread: true, unreadCounts: { lead: 10 } })
    const fresh = { ...conversation, unread: 10, firstUnread: entry(12).id }
    await page.route('**/api/orgs/acme/teams/app/conversations/lead', (route) => route.fulfill({ json: fresh }))
    const marks: string[] = []
    page.on('request', (one) => {
      if (one.method() === 'POST' && one.url().endsWith('/conversations/lead/read')) marks.push(one.postData() ?? '')
    })
    await page.setViewportSize({ width, height: 700 })
    await page.goto('/talk/acme/app/lead')
    const separator = page.locator('.talk-new-mark')
    await expect(separator).toHaveText('10 new replies')
    await expect(separator).toBeInViewport()
    await expect(page.getByText('Entry 12', { exact: true })).toBeInViewport()
    await expect(page.getByText('Entry 40', { exact: true })).not.toBeInViewport()
    await expect(page.locator('.talk-to-end')).toBeVisible()
    expect(marks).toEqual([])
    await page.locator('.talk-to-end').click()
    await expect.poll(() => marks.length).toBe(1)
    expect(JSON.parse(marks[0] ?? '{}')).toEqual({ through: NEWEST })
    await expect(separator).toHaveText('10 new replies')
  })
}

test('sends the read mark once, for the newest entry, when the end of the conversation is on the screen, and not while it is out of view', async ({ page, request }) => {
  await resetNode(request, { chart: 'sample', conversations: true, conversationUnread: true, unreadCounts: { lead: 2 } })
  await page.route('**/api/orgs/acme/teams/app/conversations/lead', (route) => route.fulfill({ json: conversation }))
  // The page takes itself to the end when it opens: held back here, so that the end stays out of view until the test scrolls to it.
  await page.addInitScript(() => {
    const own = Object.getOwnPropertyDescriptor(Element.prototype, 'scrollTop')
    if (own?.set === undefined) return
    const set = own.set
    Object.defineProperty(Element.prototype, 'scrollTop', { ...own, set(value: number) { if ((window as unknown as { __heldAtTop?: boolean }).__heldAtTop !== true) set.call(this, value) } })
    ;(window as unknown as { __heldAtTop?: boolean }).__heldAtTop = true
  })
  const marks: string[] = []
  page.on('request', (one) => {
    if (one.method() === 'POST' && one.url().endsWith('/conversations/lead/read')) marks.push(one.postData() ?? '')
  })
  await page.setViewportSize({ width: 390, height: 700 })
  await page.goto('/talk/acme/app/lead')
  await expect(page.getByRole('list', { name: 'Conversation with Lead' })).toBeVisible()
  const state = () => page.evaluate(() => ({ top: document.scrollingElement?.scrollTop ?? -1, max: (document.scrollingElement?.scrollHeight ?? 0) - window.innerHeight }))
  expect((await state()).top).toBe(0)
  expect((await state()).max).toBeGreaterThan(300)
  await page.waitForTimeout(1500)
  // Scrolled off: nothing was sent.
  expect(marks).toEqual([])
  await page.evaluate(() => {
    ;(window as unknown as { __heldAtTop?: boolean }).__heldAtTop = false
    document.scrollingElement?.scrollTo(0, document.scrollingElement.scrollHeight)
  })
  await expect.poll(() => marks.length).toBe(1)
  expect(JSON.parse(marks[0] ?? '{}')).toEqual({ through: NEWEST })
  // Once for that newest entry, however the page moves after.
  await page.evaluate(() => document.scrollingElement?.scrollTo(0, 0))
  await page.evaluate(() => document.scrollingElement?.scrollTo(0, document.scrollingElement.scrollHeight))
  await page.waitForTimeout(500)
  expect(marks).toHaveLength(1)
})

test('takes no room: the end of the thread is a zero-height mark inside it, and the conversation sits where it did', async ({ page, request }) => {
  await resetNode(request, { chart: 'sample', conversations: true, conversationUnread: true })
  await page.route('**/api/orgs/acme/teams/app/conversations/lead', (route) => route.fulfill({ json: conversation }))
  await page.setViewportSize({ width: 1280, height: 800 })
  await page.goto('/talk/acme/app/lead')
  await expect(page.getByRole('list', { name: 'Conversation with Lead' })).toBeVisible()
  const sentinel = await page.locator('.talk-thread > .talk-end').boundingBox()
  expect(sentinel?.height).toBe(0)
  const last = await page.locator('.talk-thread > li:not(.talk-end)').last().boundingBox()
  const thread = await page.locator('.talk-thread').boundingBox()
  expect(Math.round((thread?.y ?? 0) + (thread?.height ?? 0))).toBe(Math.round((last?.y ?? 0) + (last?.height ?? 0)))
})

test('a reply read in one browser is read in another: each shows the count the node gives, and the node moves it', async ({ page, browser, request }) => {
  await resetNode(request, { chart: 'sample', conversations: true, conversationUnread: true, unreadCounts: { lead: 2 } })
  const other = await browser.newPage()
  try {
    const rowOfLead = other.getByRole('list', { name: 'Agents' }).getByRole('listitem').filter({ hasText: 'Lead' })
    await other.goto('/talk')
    await expect(rowOfLead.getByText('2 new replies')).toBeAttached()

    const marked = page.waitForResponse((response) => response.request().method() === 'POST' && response.url().endsWith('/conversations/lead/read'))
    await page.goto('/talk/acme/app/lead')
    expect(await (await marked).json()).toEqual({ unread: 0 })

    await other.reload()
    await expect(rowOfLead).toBeVisible()
    await expect(rowOfLead.locator('.talk-unread')).toHaveCount(0)
  } finally {
    await other.close()
  }
})
