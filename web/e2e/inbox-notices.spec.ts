import { expect, test, type Page } from '@playwright/test'
import { HAIR, PROPOSAL_AT, enrolBrowser, openDecide, pageScrollsSideways, resetNode, stickingOut } from './helpers'

// What went wrong stands over the list in one frame, whose height does not grow with how many teams or replies it is about.

// The service worker would answer the reads itself, past what changes them here.
test.use({ serviceWorkers: 'block' })

const nameOf = (n: number) => (n === 2 ? 'The team for the delivery plans and the stock reservations of the region 2' : `Team ${n}`)

/** As many teams more, each shown as a copy that could not be refreshed, and an organization whose key is being recovered. */
async function withTeams(page: Page, count: number, { hasRecovery = false } = {}) {
  const more = Array.from({ length: count }, (_, index) => index + 1)
  await page.route('**/api/me', async (route) => {
    const response = await route.fetch()
    const me = (await response.json()) as { orgs: { id: string; teams: object[]; recovery?: object }[] }
    const orgs = me.orgs.map((org) => (org.id === 'acme' ? { ...org, teams: [...org.teams, ...more.map((n) => ({ ...org.teams[0], id: `t${n}`, label: nameOf(n) }))] } : org))
    const recovered = { ...me.orgs[0]!, id: 'other', label: 'Other', teams: [], recovery: { takesEffectAt: '2027-01-20T00:00:00Z', newRootKey: `ed25519:${'A'.repeat(43)}` } }
    await route.fulfill({ response, json: { ...me, orgs: hasRecovery ? [...orgs, recovered] : orgs } })
  })
  await page.route(/\/api\/orgs\/acme\/teams\/t\d+\/view/, async (route) => {
    const id = /teams\/(t\d+)\//.exec(route.request().url())![1]!
    const answer = (await (await page.request.get('/api/orgs/acme/teams/site/view')).json()) as { view: object; source: object }
    const label = nameOf(Number(id.slice(1)))
    await route.fulfill({ json: { ...answer, view: { ...answer.view, team: id, label }, source: { ...answer.source, error: 'connection refused', errorCode: 'couldNotReach' } } })
  })
}

/** A reply that the node refuses, and the list after it. */
async function refusedReply(page: Page) {
  await page.route('**/api/orgs/*/teams/*/envelopes', (route) => route.fulfill({ status: 409, json: { error: 'the team’s node refused: That request is not open.' } }))
  await page.goto(PROPOSAL_AT)
  await (await openDecide(page)).locator('label.inbox-option').filter({ hasText: 'Approve' }).click()
  await page.getByRole('article').getByRole('button', { name: 'Decide with “Approve”' }).click()
  await expect.poll(() => page.evaluate(() => window.localStorage.getItem('agency.outbox')), { timeout: 20_000 }).toContain('"phase":"failed"')
  await page.goto('/desk')
}

const frameOf = (page: Page) => page.locator('.inbox-notices')
/** The row of the reply that was not sent, which says so itself. */
const unsentRow = (page: Page) => page.locator('.inbox').locator('button, summary').filter({ has: page.locator('.failed-answer-label') })
const LINE = /^The requests of \d+ teams could not be read$/

for (const { width, height } of [{ width: 390, height: 844 }, { width: 1280, height: 900 }]) {
  test(`says one, three or forty teams in a line of the same height, at ${width}px`, async ({ page, request }) => {
    await resetNode(request)
    await page.setViewportSize({ width, height })
    const heights: number[] = []
    for (const count of [1, 3, 40]) {
      await page.unrouteAll({ behavior: 'ignoreErrors' })
      await withTeams(page, count)
      await page.goto('/desk')
      await expect(frameOf(page)).toContainText(count === 1 ? 'The requests of Team 1 could not be read' : `The requests of ${count} teams could not be read`)
      heights.push((await frameOf(page).boundingBox())!.height)
      expect(await pageScrollsSideways(page)).toBe(false)
      expect(await stickingOut(page)).toEqual([])
    }
    expect(Math.max(...heights) - Math.min(...heights)).toBeLessThan(HAIR)
  })

  test(`opens the forty in a list that scrolls in itself and covers no more than half the window, at ${width}px`, async ({ page, request }) => {
    await resetNode(request)
    await page.setViewportSize({ width, height })
    await withTeams(page, 40)
    await page.goto('/desk')
    await frameOf(page).getByRole('button', { name: LINE }).click()
    const card = page.getByRole('dialog', { name: 'About what could not be read' })
    await expect(card).toBeVisible()
    await expect.poll(async () => (await card.boundingBox())!.height).toBeLessThanOrEqual(Math.min(320, height / 2) + HAIR)
    const box = (await card.boundingBox())!
    expect(box.x).toBeGreaterThanOrEqual(0)
    expect(box.x + box.width).toBeLessThanOrEqual(width)
    // The last one comes into sight by scrolling the list, and the page under it stays.
    const last = card.getByRole('button', { name: 'Team 40', exact: true })
    await expect(last).not.toBeInViewport()
    await card.hover()
    await page.mouse.wheel(0, 5000)
    await expect(last).toBeInViewport({ ratio: 1 })
    expect(await page.evaluate(() => window.scrollY)).toBe(0)
    await last.click()
    await expect(card.getByText('This node could not get an answer from the team’s node.').last()).toBeInViewport()
  })
}

test('goes by the keys alone: open the list, unfold a team, and close it again', async ({ page, request }) => {
  await resetNode(request)
  await page.setViewportSize({ width: 1280, height: 900 })
  await withTeams(page, 40)
  await page.goto('/desk')
  const line = frameOf(page).getByRole('button', { name: LINE })
  await line.focus()
  await page.keyboard.press('Enter')
  const card = page.getByRole('dialog', { name: 'About what could not be read' })
  await expect(card).toBeVisible()
  await page.keyboard.press('Tab')
  const first = card.getByRole('button', { name: 'Team 1', exact: true })
  await expect(first).toBeFocused()
  await page.keyboard.press('Enter')
  await expect(first).toHaveAttribute('aria-expanded', 'true')
  await page.keyboard.press('Escape')
  await expect(card).toBeHidden()
  await expect(line).toBeFocused()
})

test.describe('by touch', () => {
  test.use({ hasTouch: true, viewport: { width: 390, height: 844 } })

  test('opens the list, unfolds a team, and reads them all again', async ({ page, request }) => {
    await resetNode(request)
    await withTeams(page, 3)
    await page.goto('/desk')
    await frameOf(page).getByRole('button', { name: LINE }).tap()
    const card = page.getByRole('dialog', { name: 'About what could not be read' })
    const long = card.getByRole('button', { name: nameOf(2) })
    await expect.poll(async () => (await long.boundingBox())!.height).toBeGreaterThanOrEqual(44)
    await long.tap()
    await expect(long).toHaveAttribute('aria-expanded', 'true')
    await page.keyboard.press('Escape')
    const read = page.waitForRequest(/\/teams\/t3\/view/)
    await frameOf(page).getByRole('button', { name: 'Read again' }).tap()
    await read
  })
})

test('says a reply that was not sent over the teams that were not read, and leads to it', async ({ page, request }) => {
  await resetNode(request)
  await enrolBrowser(page, request)
  await page.setViewportSize({ width: 390, height: 844 })
  await refusedReply(page)
  await withTeams(page, 40)
  await page.reload()
  // So low that the row stands under the edge of the window until the line leads to it.
  await page.setViewportSize({ width: 390, height: 340 })
  const lines = frameOf(page).locator('.inbox-notice')
  await expect(lines).toHaveCount(2)
  await expect(lines.first()).toContainText('1 reply could not be sent')
  await expect(lines.last()).toContainText('The requests of 40 teams could not be read')
  await expect(unsentRow(page)).not.toBeInViewport({ ratio: 1 })
  await lines.first().getByRole('button', { name: 'Show' }).click()
  await expect(unsentRow(page)).toBeFocused()
  await expect(unsentRow(page)).toBeInViewport({ ratio: 1 })
})

test('has one line for both under the warning of a recovery, and leads to the reply from the card behind it', async ({ page, request }) => {
  await resetNode(request)
  await enrolBrowser(page, request)
  await page.setViewportSize({ width: 390, height: 844 })
  await refusedReply(page)
  await withTeams(page, 40, { hasRecovery: true })
  await page.reload()
  await expect(page.locator('.recovery-notice')).toBeVisible()
  await expect(frameOf(page).locator('.inbox-notice')).toHaveCount(1)
  await frameOf(page).getByRole('button', { name: '2 kinds of notice' }).click()
  const card = page.getByRole('dialog', { name: 'Notices' })
  await expect(card).toContainText('The requests of 40 teams could not be read')
  await card.getByRole('button', { name: 'Show' }).click()
  await expect(card).toBeHidden()
  await expect(unsentRow(page)).toBeFocused()
})

test('still says which teams could not be read, and reads them again, when the file of the frame cannot be loaded', async ({ page, request }) => {
  await resetNode(request)
  await page.route(/NoticesFrame-[^/]+\.js/, (route) => route.abort())
  await withTeams(page, 3)
  await page.goto('/desk')
  const plain = page.getByRole('alert').filter({ hasText: 'The requests of 3 teams could not be read' })
  await expect(plain).toContainText('Team 1')
  await expect(plain).toContainText('This node could not get an answer from the team’s node.')
  const read = page.waitForRequest(/\/teams\/t3\/view/)
  await plain.getByRole('button', { name: 'Read again' }).click()
  await read
  await expect(frameOf(page)).toHaveCount(0)
})
