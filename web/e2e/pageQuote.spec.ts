import { expect, test } from '@playwright/test'
import { enrolBrowser, openComments, resetNode } from './helpers'
import { FRAME, REQUEST } from './pageHarness'
import { openInApp } from './pageRun'
import { withStandInRecognition } from './standInRecognition'

const executablePath = process.env.AGENCY_CHROMIUM_PATH
test.use({ launchOptions: { args: ['--site-per-process'], ...(executablePath === undefined ? {} : { executablePath }) } })
test.beforeEach(async ({ request }) => resetNode(request, { richRequests: true }))

const DOCUMENT = `<!doctype html>
<section id="cost">
  <h2>Cost per month</h2>
  <p><span id="amount">Forecast</span> for the coming week.</p>
  <p><span id="first-line">First paragraph</span></p>
  <p><span id="second-line">Second paragraph</span></p>
</section>
<section id="allocation" style="margin-top: 180px">
  <h2>Team allocations</h2>
  <p style="text-align: right"><span id="other">Allocation</span> by team.</p>
</section>
<p><span id="outside">Overview</span> for the whole page.</p>`

test('keeps the asker readable and omits the empty first comment beside a page', async ({ page, request }) => {
  await page.setViewportSize({ width: 390, height: 844 })
  await enrolBrowser(page, request)
  await page.route('**/api/orgs/acme/teams/app/view*', async (route) => {
    const response = await route.fetch()
    const snapshot = await response.json()
    const requests = snapshot.view.requests.map((item: { id: string }) => item.id === REQUEST.split(':').at(-1) ? {
      ...item, context: '', document: undefined, explanation: {
        summary: '', background: { about: '', whyNow: '', ifNobodyDecides: '' }, parts: [], page: { html: DOCUMENT, fallback: 'Cost per month.' },
      },
    } : item)
    await route.fulfill({ response, json: { ...snapshot, view: { ...snapshot.view, requests } } })
  })
  await page.goto(`/desk?item=${REQUEST}`)
  await expect(page.locator(FRAME)).toBeVisible()
  const asker = page.locator('.request-from')
  await expect(asker).toHaveText('Lead')
  await expect.poll(() => asker.evaluate((element) => element.scrollWidth <= element.clientWidth)).toBe(true)
  const drawer = await openComments(page)
  await expect(drawer.locator('.inbox-post.is-first')).toBeHidden()
  await expect(drawer.getByRole('textbox', { name: 'Comment' })).toBeVisible()
})

test('offers a comment on a selected word in a known section and shows the quote before sending', async ({ page, request }) => {
  await withStandInRecognition(page)
  await enrolBrowser(page, request)
  await openInApp(page, DOCUMENT)
  const embedded = page.frameLocator(FRAME).frameLocator('iframe')
  const offer = page.getByRole('button', { name: 'Comment on selection' })
  await embedded.locator('#amount').dblclick()
  await expect(offer).toBeVisible()
  await expect(offer).toHaveText('Comment')
  const section = await embedded.locator('#cost').boundingBox()
  const fieldBounds = await page.locator(FRAME).boundingBox()
  const button = await offer.boundingBox()
  const selected = await embedded.locator('#amount').evaluate(() => {
    const end = window.getSelection()?.getRangeAt(0).getClientRects()
    return end?.[end.length - 1]?.toJSON() as { left: number; bottom: number } | undefined
  })
  expect(section && fieldBounds && button && selected).toBeTruthy()
  if (section === null || fieldBounds === null || button === null || selected === undefined) throw new Error('The selection geometry is missing.')
  expect(button.x).toBeCloseTo(fieldBounds.x + selected.left, 0)
  expect(button.y).toBeCloseTo(fieldBounds.y + selected.bottom + 8, 0)
  expect(button.y + button.height).toBeLessThanOrEqual(section.y + section.height)
  await expect(page.getByRole('textbox', { name: 'Comment' })).toHaveCount(0)
  await offer.click()
  const composer = page.getByRole('region', { name: 'About “Cost per month”' })
  const field = composer.getByRole('textbox', { name: 'Comment' })
  await expect(composer.getByText('Cost per month', { exact: true })).toBeVisible()
  await expect(composer.getByText('“Forecast”')).toBeVisible()
  await expect(composer.getByRole('button', { name: 'Voice input' })).toBeVisible()
  await expect(composer.getByRole('button', { name: 'Send a comment' })).toBeDisabled()
  await field.fill('Please review.')
  await embedded.locator('#other').dblclick()
  await expect.poll(() => embedded.locator('#other').evaluate(() => window.getSelection()?.toString())).toBe('Allocation')
  await expect(offer).toHaveCount(0)
  await expect(composer.getByText('“Forecast”')).toBeVisible()
  await expect(field).toHaveValue('Please review.')
  await composer.getByRole('button', { name: 'Close' }).click()
  await expect(composer).toHaveCount(0)
  await expect((await openComments(page)).getByRole('textbox', { name: 'Comment' })).toHaveValue('“Forecast”\nPlease review.')
})

test('offers no comment for text selected outside the page’s listed sections', async ({ page }) => {
  await openInApp(page, DOCUMENT)
  const embedded = page.frameLocator(FRAME).frameLocator('iframe')
  await embedded.locator('#outside').dblclick()
  await expect.poll(() => embedded.locator('#outside').evaluate(() => window.getSelection()?.toString())).toBe('Overview')
  await expect(page.getByRole('button', { name: 'Comment on selection' })).toBeHidden()
})

test('quotes both selected paragraphs with a space between them', async ({ page }) => {
  await openInApp(page, DOCUMENT)
  const embedded = page.frameLocator(FRAME).frameLocator('iframe')
  const selected = await embedded.locator('#first-line').evaluate((start) => {
    const end = document.getElementById('second-line')
    if (end === null) throw new Error('The second paragraph is missing.')
    const range = document.createRange()
    range.setStart(start, 0)
    range.setEnd(end, end.childNodes.length)
    const selection = window.getSelection()
    selection?.removeAllRanges()
    selection?.addRange(range)
    return selection?.toString()
  })
  expect(selected).toMatch(/First paragraph[\r\n\t]+Second paragraph/)
  await page.getByRole('button', { name: 'Comment on selection' }).click()
  await expect(page.getByRole('region', { name: 'About “Cost per month”' }).getByText('“First paragraph Second paragraph”')).toBeVisible()
})
