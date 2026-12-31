import { mkdirSync } from 'node:fs'
import { expect, test, type Page } from '@playwright/test'
import { enrolBrowser, openComments, PROPOSAL_AT, resetNode, screenshot, trackErrors } from './helpers'

// A request that is put off, taken back or commented on moves at the press: the list, the open request, the heading's count and the menu's all say so while the node's answer is held back.
const DIRECTORY = 'e2e-screenshots'
const PROPOSAL = 'Add a second frontend agent'
const HOLD = '**/api/orgs/*/teams/*/requests/*/hold'
const ENVELOPES = '**/api/orgs/*/teams/*/envelopes'

let errors: () => string[]

test.beforeEach(async ({ page, request }) => {
  await resetNode(request, { requestHolds: true })
  errors = trackErrors(page)
  await enrolBrowser(page, request)
  await page.emulateMedia({ reducedMotion: 'reduce' })
})

/** Holds back what is sent to `url` until the test says how it ends. */
async function holdBack(page: Page, url: string): Promise<{ asked: () => number; end: (how: 'taken' | 'refused') => void }> {
  let asked = 0
  let waiting: ReadonlyArray<(how: 'taken' | 'refused') => void> = []
  await page.route(url, async (route) => {
    asked += 1
    const how = await new Promise<'taken' | 'refused'>((resolve) => (waiting = [...waiting, resolve]))
    if (how === 'taken') await route.continue()
    else await route.fulfill({ status: 409, contentType: 'application/json', body: JSON.stringify({ error: 'It was answered meanwhile.' }) })
  })
  return {
    asked: () => asked,
    end: (how) => {
      const [first, ...rest] = waiting
      if (first === undefined) throw new Error('Nothing is held back.')
      waiting = rest
      first(how)
    },
  }
}

const row = (page: Page, group: string) => page.getByRole('listbox', { name: group }).getByRole('option').filter({ hasText: PROPOSAL })
const card = (page: Page) => page.getByRole('status').filter({ has: page.getByRole('button', { name: 'Take it back now' }) })
const picture = (page: Page, name: string) => screenshot(page, { path: `${DIRECTORY}/moves-at-once-${name}.png` })

async function expectCount(page: Page, count: number): Promise<void> {
  await expect(page.getByRole('heading', { level: 1, name: 'Inbox' })).toHaveAccessibleDescription(`${count} waiting for you`)
  await expect(page.getByRole('navigation', { name: 'Main menu' }).getByRole('link', { name: `Inbox, ${count} waiting for you` })).toBeVisible()
}

async function putOff(page: Page): Promise<void> {
  await page.getByRole('button', { name: 'Put off', exact: true }).click()
  await page.getByRole('button', { name: 'No time' }).click()
}

test('puts a request off and takes it back before the node has answered either', async ({ page }) => {
  mkdirSync(DIRECTORY, { recursive: true })
  await page.setViewportSize({ width: 1280, height: 800 })
  const line = await holdBack(page, HOLD)
  await page.goto(PROPOSAL_AT)
  await expect(row(page, 'Inbox')).toBeVisible()
  await expectCount(page, 3)
  await expect(page.getByRole('navigation', { name: 'Main menu' }).getByText(PROPOSAL)).toBeVisible()
  await picture(page, 'before')

  await putOff(page)
  await expect(card(page)).toBeInViewport({ ratio: 1 })
  await expect(row(page, 'On hold')).toBeVisible()
  await expect(row(page, 'Inbox')).toHaveCount(0)
  await expectCount(page, 2)
  await expect.poll(line.asked).toBe(1)
  await picture(page, 'at-the-press')

  await card(page).getByRole('button', { name: 'Take it back now' }).click()
  await expect(card(page)).toHaveCount(0)
  await expect(row(page, 'Inbox')).toBeVisible()
  await expectCount(page, 3)
  // The second write goes once the first is answered, and nothing of the first is shown in between.
  expect(line.asked()).toBe(1)
  line.end('taken')
  await expect.poll(line.asked).toBe(2)
  await expect(card(page)).toHaveCount(0)
  await expectCount(page, 3)
  line.end('taken')
  await expect(row(page, 'Inbox')).toBeVisible()
  expect(errors()).toEqual([])
})

test('brings a request back to its place, and says why, where the node refuses to put it off', async ({ page }) => {
  mkdirSync(DIRECTORY, { recursive: true })
  await page.setViewportSize({ width: 1280, height: 800 })
  const line = await holdBack(page, HOLD)
  await page.goto(PROPOSAL_AT)
  await expectCount(page, 3)
  const before = await page.getByRole('listbox', { name: 'Inbox' }).getByRole('option').allTextContents()
  await putOff(page)
  await expect(card(page)).toBeVisible()
  await expectCount(page, 2)
  await expect.poll(line.asked).toBe(1)
  line.end('refused')
  await expect(page.getByText(/^The request was not put off\..*It was answered meanwhile\./)).toBeVisible()
  await expect(card(page)).toHaveCount(0)
  await expect(page.getByRole('listbox', { name: 'Inbox' }).getByRole('option')).toHaveText(before)
  await expectCount(page, 3)
  await picture(page, 'refused')
})

test('moves a request to those in talk as it is commented on, and keeps it there over a reload in the middle', async ({ page }) => {
  const line = await holdBack(page, ENVELOPES)
  await page.goto(PROPOSAL_AT)
  await expectCount(page, 3)
  await (await openComments(page)).getByRole('textbox', { name: 'Comment' }).fill('Which date?')
  await page.getByRole('button', { name: 'Send a comment' }).click()
  await expect(row(page, 'In talk')).toBeVisible()
  await expect(row(page, 'Inbox')).toHaveCount(0)
  await expectCount(page, 2)
  await expect.poll(line.asked).toBe(1)
  await page.reload()
  await expect(row(page, 'In talk')).toBeVisible()
  await expectCount(page, 2)
  await expect.poll(line.asked).toBe(2)
  line.end('refused')
  line.end('taken')
  await expect.poll(() => page.evaluate(() => (JSON.parse(window.localStorage.getItem('agency.outbox') ?? '[]') as unknown[]).length)).toBe(0)
  await expect(row(page, 'In talk')).toBeVisible()
  await expectCount(page, 2)
})
