import { mkdirSync } from 'node:fs'
import { expect, test } from '@playwright/test'
import { decisionsTaken, enrolBrowser, resetNode, showFirstRequest, trackErrors, screenshot, openHandled, openDecide } from './helpers'

const DIRECTORY = 'e2e-screenshots'
const PROPOSAL = 'Add a second frontend agent'
const NEXT = 'Drop support for the old export format?'
const ENVELOPES = '**/api/orgs/*/teams/*/envelopes'
const KEPT_FAILED = '.failed-answer-rows details'

let errors: () => string[]

test.beforeEach(async ({ page, request }) => {
  errors = trackErrors(page)
  await resetNode(request)
  await enrolBrowser(page, request)
})

async function approve(page: import('@playwright/test').Page): Promise<void> {
  await page.goto('/desk')
  await showFirstRequest(page)
  const paper = page.getByRole('article')
  await (await openDecide(page)).locator('label.inbox-option').filter({ hasText: 'Approve' }).click()
  await paper.getByRole('button', { name: 'Decide with “Approve”' }).click()
}

test('allows moving to the next request while a slow node has not answered, and the decision still arrives', async ({ page, request }) => {
  let release: () => void = () => undefined
  const held = new Promise<void>((resolve) => {
    release = resolve
  })
  await page.route(ENVELOPES, async (route) => {
    await held
    await route.continue()
  })
  await approve(page)
  const next = page.getByRole('button', { name: 'Next request' })
  await expect(next).toBeVisible({ timeout: 2_000 })
  await expect(page.getByText('Sending…')).toHaveCount(0)
  await next.click()
  await expect(page.getByRole('article').getByRole('heading', { level: 2 })).toHaveText(NEXT, { timeout: 2_000 })
  await expect(page.getByRole('option', { name: new RegExp(PROPOSAL) })).toHaveCount(0)
  await expect(await openHandled(page)).toContainText(PROPOSAL)
  await expect(page.getByText('Sending…')).toHaveCount(0)
  expect(((await (await request.get('/__mock/envelopes')).json()) as unknown[]).length).toBe(0)
  release()
  await decisionsTaken(page, request)
  expect(((await (await request.get('/__mock/envelopes')).json()) as unknown[]).length).toBe(1)
  await expect(page.getByRole('option', { name: new RegExp(PROPOSAL) })).toHaveCount(0)
  expect(errors()).toEqual([])
})

test('keeps a decision the node did not take, survives a reload, and sends the same one when the page is opened again', async ({ page, request }) => {
  await page.route(ENVELOPES, (route) => route.abort('connectionrefused'))
  await approve(page)
  // Nothing is said of a connection that was lost: the decision is among what was handled as made, and kept in the browser.
  await expect(await openHandled(page)).toContainText(PROPOSAL)
  await expect.poll(() => page.evaluate(() => (JSON.parse(window.localStorage.getItem('agency.outbox') ?? '[]') as unknown[]).length)).toBe(1)
  await expect(page.locator(KEPT_FAILED)).toHaveCount(0)
  // A reload loses nothing: the request is still off the pile, and the same decision is tried again when the page is open.
  await page.unroute(ENVELOPES)
  await page.reload()
  await expect(page.getByRole('option', { name: new RegExp(PROPOSAL) })).toHaveCount(0)
  await decisionsTaken(page, request)
  const accepted = (await (await request.get('/__mock/envelopes')).json()) as Array<{ body: { id: string } }>
  expect(accepted).toHaveLength(1)
})

for (const [theme, width, height] of [['light', 1280, 900], ['dark', 390, 844]] as const) {
  test(`opens the ordinary waiting row of a stopped answer, in ${theme} at ${width}px`, async ({ page }) => {
    mkdirSync(DIRECTORY, { recursive: true })
    await page.setViewportSize({ width, height })
    await page.route(ENVELOPES, (route) => route.fulfill({ status: 409, contentType: 'application/json', body: JSON.stringify({ error: 'the team’s node refused: That request is not open.' }) }))
    await page.goto(`/desk?theme=${theme}`)
    await showFirstRequest(page)
    const paper = page.getByRole('article')
    await (await openDecide(page)).locator('label.inbox-option').filter({ hasText: 'Approve' }).click()
    await paper.getByRole('button', { name: 'Decide with “Approve”' }).click()
    if (width === 390) {
      await expect(paper).toContainText('the team’s node refused: That request is not open.')
      await paper.getByRole('button', { name: 'Inbox' }).click()
    }
    const row = page.getByRole('option', { name: new RegExp(PROPOSAL) })
    await expect(row).toContainText('Could not be sent')
    await expect(page.locator(KEPT_FAILED)).toHaveCount(0)
    await row.click()
    await expect(paper).toContainText('the team’s node refused: That request is not open.')
    await expect(paper).toContainText('This answer did not decide the request.')
    await expect(paper.getByRole('button', { name: 'Retry' })).toHaveCount(0)
    await expect(paper.getByRole('button', { name: 'Decide again' })).toBeVisible()
    await expect(page.locator('li.decided.is-kept.is-failed')).toHaveCount(0)
    await expect(page.locator('.inbox-card').filter({ hasText: PROPOSAL }).locator('.inbox-new-dot')).toHaveCount(0)
    await screenshot(page, { path: `${DIRECTORY}/waiting-failed-${theme}-${width}.png`, animations: 'disabled' })
    expect(await page.evaluate(() => document.documentElement.scrollWidth <= window.innerWidth)).toBe(true)
    await paper.getByRole('button', { name: 'Decide again' }).click()
    if (width === 390) await paper.getByRole('button', { name: 'Inbox' }).click()
    await expect(row).toHaveCount(1)
    await expect(row).not.toContainText('Could not be sent')
  })
}
