import { expect, test } from '@playwright/test'
import { acceptedEnvelopes, decisionsTaken, enrolBrowser, resetNode, trackErrors, openHandled, PROPOSAL_AT, settled, openDecide } from './helpers'
import { withStandInRecognition } from './standInRecognition'

const PROPOSAL = 'Add a second frontend agent'
const PENDING = 'Drop support for the old export format?'
const QUESTION = 'Which database should the app use in production?'
const PROPOSAL_ID = 'r-20261124-113000-c3d4'

let errors: () => string[]

test.beforeEach(async ({ page, request }) => {
  await resetNode(request)
  errors = trackErrors(page)
})

test.afterEach(() => {
  expect(errors()).toEqual([])
})

test('lists the most urgent request first and opens none by itself, from a page that carries the node’s token and security headers', async ({ page }) => {
  const response = await page.goto('/desk')
  expect(response?.headers()['content-security-policy']).toContain("script-src 'self'")
  await expect(page.locator('meta[name="agency-token"]')).toHaveAttribute('content', 'mock-token')
  await expect(page.getByRole('heading', { level: 1 })).toHaveText('Inbox')
  await expect(page.getByRole('region', { name: 'Inbox' })).toBeVisible()
  await expect(page.getByText(/^Requests for you/)).toHaveCount(0)
  const first = page.getByRole('region', { name: 'Inbox' }).getByRole('option').first()
  await expect(first).toContainText(PROPOSAL)
  await expect(page.getByRole('article')).toHaveCount(0)
  await first.click()
  await expect(page.getByRole('article').getByRole('heading', { level: 2 })).toHaveText(PROPOSAL)
  await expect(page.getByRole('article').locator('.request-meta')).toHaveText(/^\S*Lead\s*App/)
})

test('decides a proposal, keeps the answer in view and offers the next request', async ({ page, request }) => {
  await enrolBrowser(page, request)
  await page.goto(PROPOSAL_AT)
  const paper = page.getByRole('article')
  await (await openDecide(page)).locator('label.inbox-option').filter({ hasText: 'Approve' }).click()
  await paper.getByRole('textbox', { name: /^Comment/ }).fill('Start next week.')
  await paper.getByRole('button', { name: 'Decide with “Approve”' }).click()

  await expect(page.getByRole('option', { name: new RegExp(PROPOSAL) })).toHaveCount(0)
  await expect(paper.getByRole('heading', { level: 2 })).toHaveText(PROPOSAL)
  await expect(paper.getByText('Decided on “Approve”')).toBeVisible()
  await expect(paper.getByText('Start next week.')).toBeVisible()
  await paper.getByRole('button', { name: 'Next request' }).click()
  await expect(paper.getByRole('heading', { level: 2 })).toHaveText(PENDING)
  await decisionsTaken(page, request)

  const snapshot = (await (await request.get('/api/orgs/acme/teams/app/view')).json()) as { view: { requests: Array<{ id: string }> } }
  expect(snapshot.view.requests.map((one) => one.id)).not.toContain(PROPOSAL_ID)

  // The request has left the team's view, but the log under the pile still names it, with where it stands.
  const recent = await openHandled(page)
  await expect(recent.getByRole('listitem').first()).toContainText(PROPOSAL)
  // A handled row still spans the list when the request has loaded the drawer's styles.
  const groupWidth = await recent.evaluate((group) => group.clientWidth)
  expect(await recent.getByRole('listitem').first().evaluate((row) => row.clientWidth)).toEqual(groupWidth)
  const log = (await (await request.get('/api/decisions?limit=1')).json()) as { entries: Array<{ title?: string; target: string }> }
  expect(log.entries[0]).toMatchObject({ title: PROPOSAL, target: PROPOSAL_ID })
})

test('works from the keyboard: j and k move, a number picks, Control+Enter sends', async ({ page, request }) => {
  await enrolBrowser(page, request)
  await page.goto(PROPOSAL_AT)
  await expect(page.getByRole('article').getByRole('heading', { level: 2 })).toHaveText(PROPOSAL)
  await page.keyboard.press('j')
  await expect(page.getByRole('article').getByRole('heading', { level: 2 })).toHaveText(QUESTION)
  await page.keyboard.press('k')
  await page.keyboard.press('2')
  await expect(page.getByRole('checkbox', { name: /Reject/ })).toBeChecked()
  await page.keyboard.press('Control+Enter')
  await decisionsTaken(page, request)
  const snapshot = (await (await request.get('/api/orgs/acme/teams/app/view')).json()) as { view: { requests: Array<{ id: string }> } }
  expect(snapshot.view.requests.map((one) => one.id)).not.toContain(PROPOSAL_ID)
})

test('keeps handled times on one line beside a long title in the split inbox', async ({ page }) => {
  await page.setViewportSize({ width: 1280, height: 900 })
  await page.clock.setFixedTime(new Date('2026-11-25T12:30:00Z'))
  const title = '日本語の長いタイトルを持つリクエストへの対応を確認する'.repeat(3)
  await page.route('**/api/decisions?*', (route) => route.fulfill({
    json: {
      entries: [{
        id: 'handled-with-long-title', org: 'acme', team: 'app', kind: 'answer', target: 'earlier-request',
        title, text: '', decidedAt: '2026-11-25T12:10:00Z', state: { kind: 'applied' },
      }],
    },
  }))
  await page.goto(PROPOSAL_AT + '&lang=ja')
  await expect(page.getByRole('article')).toBeVisible()
  const row = (await openHandled(page, '対応済み')).getByRole('listitem').filter({ hasText: title })
  const time = row.locator('time')
  await expect(time).toHaveText(/20\s*分前/)
  const lines = await time.evaluate((element) => {
    const text = document.createRange()
    text.selectNodeContents(element)
    return text.getClientRects().length
  })
  expect(lines).toBe(1)
})

test('asks for an answer before sending anything', async ({ page, request }) => {
  await enrolBrowser(page, request)
  await page.goto(PROPOSAL_AT)
  // Nothing is picked or written: the button that decides cannot be pressed.
  const box = await openDecide(page)
  await expect(box.getByRole('button', { name: 'Decide', exact: true })).toBeDisabled()
  const snapshot = (await (await request.get('/api/orgs/acme/teams/app/view')).json()) as { view: { requests: unknown[] } }
  expect(snapshot.view.requests).toHaveLength(3)
})

test('reports a decision the node queued for later', async ({ page, request }) => {
  await resetNode(request, { outcome: 'queued' })
  await enrolBrowser(page, request)
  await page.goto(PROPOSAL_AT)
  await (await openDecide(page)).locator('label.inbox-option').filter({ hasText: 'Approve' }).click()
  await page.getByRole('button', { name: 'Decide with “Approve”' }).click()
  // The node took it (queued): the node has it and the request does not come back while the log says it waits.
  await decisionsTaken(page, request)
  await expect(page.getByRole('option', { name: new RegExp(PROPOSAL) })).toHaveCount(0)
  // The node holds it: nothing of that is said.
  await expect((await openHandled(page)).getByRole('listitem').first()).not.toContainText(/delivered/i)
})

test('brings a request in as it is pressed, and not as the page opens on its address', async ({ page, request }) => {
  await resetNode(request)
  await page.setViewportSize({ width: 1280, height: 800 })
  await page.addInitScript(() => {
    const started: string[] = []
    ;(window as unknown as { started: string[] }).started = started
    document.addEventListener('animationstart', (event) => started.push(event.animationName))
  })
  const entries = () => page.evaluate(() => (window as unknown as { started: string[] }).started.filter((name) => name === 'inbox-enter').length)
  const heading = page.getByRole('article').getByRole('heading', { level: 2 })
  await page.goto(PROPOSAL_AT)
  await expect(heading).toHaveText(PROPOSAL)
  await settled(page)
  // Neither the shape of the request while it was read nor the request that took its place came in.
  expect(await entries()).toBe(0)
  await page.getByRole('option', { name: /Drop support for the old export format/ }).click()
  await expect(heading).toHaveText(PENDING)
  await expect.poll(entries).toBeGreaterThan(0)
})

test('answers a pending decision in free text', async ({ page, request }) => {
  await enrolBrowser(page, request)
  await page.goto('/desk')
  await page.getByRole('option', { name: /Drop support for the old export format/ }).click()
  await expect(page.getByRole('article').getByRole('heading', { level: 2 })).toHaveText(PENDING)
  await settled(page)
  const box = await openDecide(page)
  await box.getByRole('textbox', { name: 'Your answer' }).fill('Drop it in the next release.')
  await box.getByRole('button', { name: 'Decide' }).click()
  // The request leaves the pile at once; the node has the decision once it has been taken.
  await expect(page.getByRole('option', { name: /Drop support for the old export format/ })).toHaveCount(0)
  await decisionsTaken(page, request)
  expect(((await (await request.get('/__mock/envelopes')).json()) as unknown[]).length).toBe(1)
})

test('warns when a team’s data is a stale copy', async ({ page, request }) => {
  await resetNode(request, { siteError: 'connection refused' })
  await page.goto('/desk')
  const line = page.locator('.inbox-notices')
  await line.getByRole('button', { name: /could not be read$/ }).click()
  await expect(line.getByText('Its node could not be reached: connection refused')).toBeVisible()
})

test('asks before it signs: a confirmation says what is sent, can be cancelled, and is turned off by "do not ask again", which the settings turn back on', async ({ page, request }) => {
  await enrolBrowser(page, request)
  // The confirmation is on, as it is until it is turned off.
  await page.evaluate(() => window.localStorage.setItem('agency.inbox.confirmBefore', 'on'))
  await page.goto(PROPOSAL_AT)
  const paper = page.getByRole('article')
  await (await openDecide(page)).locator('label.inbox-option').filter({ hasText: 'Approve' }).click()
  await paper.getByRole('button', { name: 'Decide with “Approve”' }).click()
  const sheet = page.getByRole('alertdialog', { name: 'Decide on “Approve”?' })
  await expect(sheet).toContainText('This cannot be undone.')
  await sheet.getByRole('button', { name: 'Cancel' }).click()
  await expect(sheet).toHaveCount(0)
  expect(await acceptedEnvelopes(request)).toBe(0)
  await openDecide(page)
  await paper.getByRole('button', { name: 'Decide with “Approve”' }).click()
  await sheet.getByRole('checkbox', { name: 'Don’t ask next time' }).check()
  await sheet.getByRole('button', { name: 'Decide' }).click()
  await decisionsTaken(page, request)
  expect(await page.evaluate(() => window.localStorage.getItem('agency.inbox.confirmBefore'))).toBe('off')
  // The settings hold the same value, and turn it back on.
  await withStandInRecognition(page)
  await page.goto('/settings?item=look')
  const toggle = page.getByRole('switch', { name: 'Confirm before sending' })
  await expect(toggle).not.toBeChecked()
  await toggle.check()
  expect(await page.evaluate(() => window.localStorage.getItem('agency.inbox.confirmBefore'))).toBeNull()
})

test('the open request takes the whole window and gives it back, and words chosen in it begin a comment', async ({ page, request }) => {
  await resetNode(request)
  await enrolBrowser(page, request)
  await page.setViewportSize({ width: 1280, height: 800 })
  await page.goto(PROPOSAL_AT)
  const paper = page.getByRole('article')
  await expect(paper.getByRole('heading', { level: 2 })).toHaveText(PROPOSAL)
  await settled(page)
  const menu = page.locator('[data-slot="sidebar"]')
  await paper.getByRole('button', { name: 'Show this request in full screen' }).click()
  await expect(menu).toBeHidden()
  await expect(page.locator('#desk-list')).toBeHidden()
  expect((await paper.boundingBox())?.width).toBe(1280)
  await page.keyboard.press('Escape')
  await expect(menu).toBeVisible()
  await expect(page.locator('#desk-list')).toBeVisible()

  await paper.locator('.request-body p').first().click({ clickCount: 3, position: { x: 20, y: 8 } })
  await paper.locator('.chosen-words').click()
  const field = page.getByRole('complementary', { name: 'Comments' }).getByRole('textbox', { name: 'Comment' })
  await expect(field).toBeFocused()
  await expect(field).toHaveValue(/^“.+”\n$/)
})
