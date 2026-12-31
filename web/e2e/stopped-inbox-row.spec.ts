import { expect, test, type Page } from '@playwright/test'
import { enrolBrowser, openDecide, resetNode } from './helpers'

const TITLE = 'Add a second frontend agent'
const REQUEST = new RegExp(TITLE)
const FAILURE = 'The team still has the request and refused this answer.'
const ENVELOPES = '**/api/orgs/*/teams/*/envelopes'
const APP_VIEW = '**/api/orgs/acme/teams/app/view*'
const waitingRows = (page: Page) => page.locator('.inbox').getByRole('listbox', { name: 'Inbox', exact: true })
const stoppedRow = (page: Page) => waitingRows(page).getByRole('option', { name: REQUEST })
const FAILURE_TAG = '.failed-answer-label'

test.use({ serviceWorkers: 'block' })

async function refuseOne(page: Page): Promise<{ posts: () => number; order: readonly string[]; count: string }> {
  let posted = 0
  await page.route(ENVELOPES, async (route) => {
    posted += 1
    await route.fulfill({ status: 409, json: { error: FAILURE } })
  })
  await page.goto('/desk')
  await expect(stoppedRow(page)).toBeVisible()
  const order = await waitingRows(page).getByRole('option').locator('.inbox-title').allTextContents()
  const count = await page.getByRole('heading', { name: 'Inbox', exact: true }).getAttribute('aria-description')
  if (count === null) throw new Error('The completed inbox read should say how many items wait')
  await stoppedRow(page).click()
  await (await openDecide(page)).locator('label.inbox-option').filter({ hasText: 'Approve' }).click()
  await page.getByRole('article').getByRole('button', { name: 'Decide with “Approve”' }).click()
  await expect(page.getByRole('article')).toContainText(FAILURE)
  return { posts: () => posted, order, count }
}

async function expectOrdinaryFailure(page: Page, order: readonly string[], count: string): Promise<void> {
  await expect(stoppedRow(page)).toHaveCount(1)
  await expect(stoppedRow(page).locator('.inbox-sub')).toContainText('App')
  await expect(stoppedRow(page).locator(FAILURE_TAG)).toHaveText('Could not be sent')
  await expect(waitingRows(page).getByRole('option').locator('.inbox-title')).toHaveText([...order])
  await expect(page.getByRole('heading', { name: 'Inbox', exact: true })).toHaveAttribute('aria-description', count)
  const menu = page.getByRole('navigation', { name: 'Main menu' })
  await expect(menu.getByRole('link', { name: `Inbox, ${count}` })).toBeVisible()
  await expect(menu.getByRole('link', { name: TITLE })).toHaveAttribute('href', /^\/desk\?item=/)
  await expect(page.locator('.failed-answer-rows summary').filter({ hasText: TITLE })).toHaveCount(0)
}

test('keeps the stopped answer in the same ordinary row and through reload without a second send', async ({ page, request }) => {
  await resetNode(request)
  await enrolBrowser(page, request)
  await page.setViewportSize({ width: 1280, height: 900 })
  const { posts, order, count } = await refuseOne(page)
  await expectOrdinaryFailure(page, order, count)

  let release!: () => void
  let arrived!: () => void
  const blocked = new Promise<void>((resolve) => { release = resolve })
  const didArrive = new Promise<void>((resolve) => { arrived = resolve })
  await page.route(APP_VIEW, async (route) => {
    arrived()
    await blocked
    await route.continue()
  })
  await page.evaluate(() => window.localStorage.removeItem('agency.inbox.seen'))
  await page.goto('/desk')
  await didArrive
  await expect(page.locator('.failed-answer-rows summary').filter({ hasText: TITLE })).toHaveCount(0)
  release()

  await expectOrdinaryFailure(page, order, count)
  await expect(stoppedRow(page).locator('.inbox-new-dot')).toBeVisible()
  await page.getByRole('button', { name: 'One by one' }).click()
  const run = page.getByRole('dialog', { name: 'One by one' })
  await expect(run.getByRole('progressbar')).toHaveAttribute('aria-valuemax', '2')
  await expect(run.getByRole('heading', { name: TITLE })).toHaveCount(0)
  await run.getByRole('button', { name: 'Back to the inbox' }).click()
  await stoppedRow(page).click()
  const detail = page.getByRole('article')
  await expect(detail.getByRole('heading', { name: TITLE })).toBeVisible()
  await expect(detail).toContainText(FAILURE)
  await expect(detail.getByRole('button', { name: 'Retry' })).toHaveCount(0)
  await expect(detail.getByRole('button', { name: 'Decide', exact: true })).toHaveCount(0)
  await detail.getByRole('button', { name: 'Show this request in full screen' }).click()
  await expect(page.locator('.inbox-card').filter({ hasText: TITLE }).locator('.inbox-new-dot')).toHaveCount(0)
  await detail.getByRole('button', { name: 'Leave full screen' }).click()
  await expect(stoppedRow(page).locator(FAILURE_TAG)).toBeVisible()
  await detail.getByRole('button', { name: 'Decide again' }).click()
  await expect(stoppedRow(page).locator(FAILURE_TAG)).toHaveCount(0)
  await expect(await openDecide(page)).toBeVisible()
  expect(posts()).toBe(1)
})

test('uses the disclosure for a stopped answer only after the team no longer supplies the request', async ({ page, request }) => {
  await resetNode(request)
  await enrolBrowser(page, request)
  await page.setViewportSize({ width: 1280, height: 900 })
  const { posts } = await refuseOne(page)
  await page.route(APP_VIEW, async (route) => {
    const response = await route.fetch()
    const snapshot = await response.json() as {
      view: { requests: Array<{ id: string; title: string }> }
      mine: string[]
    }
    const gone = snapshot.view.requests.find(({ title }) => title === TITLE)?.id
    await route.fulfill({ response, json: { ...snapshot, view: { ...snapshot.view, requests: snapshot.view.requests.filter(({ id }) => id !== gone) }, mine: snapshot.mine.filter((id) => id !== gone) } })
  })
  await page.goto('/desk')
  const disclosure = page.locator('.failed-answer-rows details').filter({ hasText: TITLE })
  await expect(disclosure.locator('summary')).toBeVisible()
  await expect(stoppedRow(page)).toHaveCount(0)
  await disclosure.locator('summary').click()
  await expect(disclosure).toContainText(FAILURE)
  await disclosure.getByRole('button', { name: `Discard: ${TITLE}` }).click()
  await expect(disclosure).toHaveCount(0)
  await expect(stoppedRow(page)).toHaveCount(0)
  expect(posts()).toBe(1)
})
