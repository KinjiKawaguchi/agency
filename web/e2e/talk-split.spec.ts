import { mkdirSync } from 'node:fs'
import { expect, test, type Page } from '@playwright/test'
import { pageScrollsSideways, resetNode, stickingOut, trackErrors, screenshot } from './helpers'

// The list in a real browser: alone on the page while nothing is open; then beside the open conversation on a wide screen, and on a phone the conversation alone, with the way
// back to the list.

const DIRECTORY = 'e2e-screenshots'
const VIEWPORTS = [
  { name: 'wide', width: 1280, height: 800 },
  { name: '390', width: 390, height: 800 },
] as const

let errors: () => string[]
test.beforeEach(({ page }) => {
  mkdirSync(DIRECTORY, { recursive: true })
  errors = trackErrors(page)
})
test.afterEach(() => {
  expect(errors()).toEqual([])
})

async function withAgents(page: Page): Promise<void> {
  const agent = (talkWith: string, label: string, team: string, over: object = {}) => ({ org: 'acme', team, teamLabel: team === 'app' ? 'App' : 'Web', talkWith, label, state: 'idle', isAwaitingReply: false, last: { at: new Date(Date.now() - 3_600_000).toISOString(), kind: 'reply' }, ...over })
  await page.route('**/api/conversations', (route) =>
    route.fulfill({ json: { agents: [agent('lead', 'Lead', 'app', { state: 'working' }), agent('swe-1', 'SWE 1', 'app', { isAwaitingReply: true }), agent('designer', 'Designer', 'web')], unavailable: [{ org: 'acme', team: 'ios' }] } }),
  )
}

const box = (page: Page, selector: string) => page.locator(selector).first().boundingBox()

for (const theme of ['light', 'dark'] as const) {
  for (const viewport of VIEWPORTS) {
    test(`shows the list and the choice, then the open conversation beside it, in ${theme} at ${viewport.name} width`, async ({ page, request }) => {
      await resetNode(request, { chart: 'sample', conversations: true })
      await withAgents(page)
      await page.setViewportSize({ width: viewport.width, height: viewport.height })
      await page.goto(`/talk?theme=${theme}`)
      await expect(page.getByRole('list', { name: 'Agents' })).toBeVisible()
      const isWide = viewport.width >= 720
      // The list has the page until a conversation is open.
      await expect(page.locator('.talk-detail')).toHaveCount(0)
      expect((await box(page, '.talk-list'))?.width ?? 0).toBeGreaterThan(viewport.width >= 720 ? 600 : 300)
      expect(await pageScrollsSideways(page)).toBe(false)
      await screenshot(page, { path: `${DIRECTORY}/talk-split-nothing-open-${theme}-${viewport.name}.png`, animations: 'disabled' })

      await page.getByRole('link', { name: 'Open the conversation with Lead' }).click()
      await expect(page.getByRole('heading', { level: 1, name: 'Lead' })).toBeVisible()
      if (isWide) {
        await expect(page.getByRole('list', { name: 'Agents' })).toBeVisible()
        // It has moved to the side of the open one.
        await expect.poll(async () => (await box(page, '.talk-list-pane'))?.width).toBe(296)
        await expect(page.getByRole('link', { name: 'Open the conversation with Lead' })).toHaveAttribute('aria-current', 'page')
      } else {
        await expect(page.getByRole('list', { name: 'Agents' })).toBeHidden()
      }
      expect(await pageScrollsSideways(page)).toBe(false)
      expect(await stickingOut(page)).toEqual([])
      await screenshot(page, { path: `${DIRECTORY}/talk-split-open-${theme}-${viewport.name}.png`, animations: 'disabled' })
    })

    test(`says the list could not be read, in its own place, in ${theme} at ${viewport.name} width`, async ({ page, request }) => {
      await resetNode(request, { chart: 'sample', conversations: true })
      await page.route('**/api/conversations', (route) => route.fulfill({ status: 400, json: { error: 'The node did not understand the read.' } }))
      await page.setViewportSize({ width: viewport.width, height: viewport.height })
      await page.goto(`/talk?theme=${theme}`)
      const alert = page.getByRole('alert')
      // A refusal that another try would not change is told at once; a node that is down is tried again for half a minute first, with the skeleton in the list's place.
      await expect(alert).toBeVisible()
      await expect(alert.getByRole('button', { name: 'Read again' })).toBeVisible()
      await screenshot(page, { path: `${DIRECTORY}/talk-split-unreadable-${theme}-${viewport.name}.png`, animations: 'disabled' })
    })
  }
}

test('keeps the open conversation when the window changes between wide and a phone, and shows the way back only on a phone', async ({ page, request }) => {
  await resetNode(request, { chart: 'sample', conversations: true })
  await withAgents(page)
  await page.setViewportSize({ width: 1280, height: 800 })
  await page.goto('/talk/acme/app/lead')
  await expect(page.getByRole('heading', { level: 1, name: 'Lead' })).toBeVisible()
  const back = page.locator('.talk-detail .talk-back')
  await expect(back).toBeHidden()
  await expect(page.getByRole('list', { name: 'Agents' })).toBeVisible()
  await page.setViewportSize({ width: 390, height: 800 })
  await expect(page.getByRole('heading', { level: 1, name: 'Lead' })).toBeVisible()
  await expect(back).toBeVisible()
  await expect(page.getByRole('list', { name: 'Agents' })).toBeHidden()
  await back.click()
  await expect(page.getByRole('list', { name: 'Agents' })).toBeVisible()
  await expect(page.getByRole('heading', { level: 1, name: 'Lead' })).toBeHidden()
  await page.setViewportSize({ width: 1280, height: 800 })
  await expect(page.getByRole('list', { name: 'Agents' })).toBeVisible()
  await expect(page.locator('.talk-detail')).toHaveCount(0)
})

test('scrolls the list and the open conversation each by itself on a wide screen, with the search at the top of the list and the box at the foot of the conversation', async ({ page, request }) => {
  await resetNode(request, { chart: 'sample', conversations: true })
  const agents = Array.from({ length: 40 }, (_, index) => ({ org: 'acme', team: 'app', teamLabel: 'App', talkWith: index === 0 ? 'lead' : `swe-${index}`, label: index === 0 ? 'Lead' : `SWE ${index}`, state: 'idle', isAwaitingReply: false, last: { at: new Date(Date.now() - (index + 1) * 3_600_000).toISOString(), kind: 'reply' } }))
  await page.route('**/api/conversations', (route) => route.fulfill({ json: { agents, unavailable: [] } }))
  const entry = (index: number) => ({ kind: 'message', id: index.toString(16).padStart(32, '0'), at: new Date(Date.now() - (60 - index) * 3_600_000).toISOString(), text: `Entry ${index}`, state: 'delivered' })
  await page.route('**/api/orgs/acme/teams/app/conversations/lead', (route) =>
    route.fulfill({ json: { org: 'acme', team: 'app', teamLabel: 'App', talkWith: 'lead', label: 'Lead', state: 'idle', readAt: new Date().toISOString(), isAwaitingReply: false, entries: Array.from({ length: 40 }, (_, index) => entry(index + 1)) } }),
  )
  await page.setViewportSize({ width: 1280, height: 800 })
  await page.goto('/talk/acme/app/lead')
  await expect(page.getByRole('list', { name: 'Conversation with Lead' })).toBeVisible()
  await page.getByRole('button', { name: 'Show the 32 earlier entries' }).click()
  const at = () =>
    page.evaluate(() => {
      const list = document.querySelector('.talk-list-pane') as HTMLElement
      const detail = document.querySelector('.talk-detail') as HTMLElement
      const page = document.scrollingElement as HTMLElement
      const edge = (selector: string) => (document.querySelector(selector) as HTMLElement).getBoundingClientRect()
      return {
        list: list.scrollTop,
        listMax: list.scrollHeight - list.clientHeight,
        listTop: list.getBoundingClientRect().top,
        detail: detail.scrollTop,
        detailMax: detail.scrollHeight - detail.clientHeight,
        detailBottom: detail.getBoundingClientRect().bottom,
        pageMax: page.scrollHeight - page.clientHeight,
        bar: edge('.talk-seek').top,
        dock: edge('.talk-dock').bottom,
      }
    })
  // Both panes have more than the screen holds, and the page itself has nothing to scroll.
  await expect.poll(async () => (await at()).detailMax).toBeGreaterThan(200)
  let before = await at()
  expect(before.pageMax).toBeLessThanOrEqual(0)
  expect(before.listMax).toBeGreaterThan(200)
  expect(before.detailMax).toBeGreaterThan(200)
  expect(before.list).toBe(0)

  // Scrolling the list leaves the conversation where it was, and the search stays at the top of the list.
  await page.locator('.talk-list-pane').hover()
  await page.mouse.wheel(0, 600)
  await expect.poll(async () => (await at()).list).toBeGreaterThan(0)
  let after = await at()
  expect(after.detail).toBe(before.detail)
  expect(after.pageMax).toBeLessThanOrEqual(0)
  expect(after.bar).toBeCloseTo(after.listTop, 0)

  // Scrolling the conversation leaves the list where it was, and the box to write stays at the foot of the conversation.
  before = after
  await page.locator('.talk-thread').hover()
  await page.mouse.wheel(0, 600)
  await expect.poll(async () => (await at()).detail).toBeGreaterThan(before.detail)
  after = await at()
  expect(after.list).toBe(before.list)
  expect(after.dock).toBeCloseTo(after.detailBottom, 0)
  await screenshot(page, { path: `${DIRECTORY}/talk-split-scrolled-apart-wide.png`, animations: 'disabled' })
})
