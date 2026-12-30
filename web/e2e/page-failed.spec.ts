import { expect, test } from '@playwright/test'
import { resetNode, showFirstRequest, PROPOSAL_AT } from './helpers'
import { FRAME, withPage } from './pageHarness'

// The service worker would answer for the file it keeps; here the network is what answers.
test.use({ serviceWorkers: 'block' })

test('a part whose styles are lost leaves the menu and a way back, and a reload brings the page', async ({ page, request }) => {
  await resetNode(request)
  let asked = 0
  let isLost = true
  await page.route(/\/assets\/Markdown-[^/]+\.css$/, (route) => {
    asked += 1
    return isLost ? route.abort('internetdisconnected') : route.continue()
  })
  await page.goto(PROPOSAL_AT)
  const notice = page.getByRole('main').getByRole('alert').filter({ hasText: 'This page could not be loaded.' })
  await expect(notice).toBeVisible()
  await expect(page.getByRole('navigation', { name: 'Main menu' })).toBeVisible()
  await expect(page.getByText('Something went wrong!')).toHaveCount(0)
  isLost = false
  await notice.getByRole('button', { name: 'Reload' }).click()
  await showFirstRequest(page)
  await expect(page.getByRole('heading', { name: 'Add a second frontend agent' })).toBeVisible()
  await expect(notice).toHaveCount(0)
  expect(asked).toBeGreaterThan(1)
})

for (const width of [390, 1280]) {
  test(`a missing request page offers a framed plain-text fallback at ${width}px`, async ({ page, request }) => {
    await resetNode(request, { richRequests: true })
    await page.setViewportSize({ width, height: 844 })
    const plain = 'The author supplied this plain-text explanation.'
    await withPage(page, '<!doctype html><title>Explanation</title><p>This is the page.</p>', plain)
    await page.route(/\/assets\/PageMain-[^/]+\.js$/, (route) => route.abort('internetdisconnected'))
    await page.goto(PROPOSAL_AT)
    const notice = page.getByRole('alert').filter({ hasText: 'The page could not be displayed' })
    await expect(notice.getByRole('button', { name: 'Load it again' })).toBeVisible()
    const [frame, pane] = await Promise.all([notice.boundingBox(), page.locator('.page-pane').boundingBox()])
    expect(frame!.x - pane!.x).toBe(16)
    expect(pane!.x + pane!.width - frame!.x - frame!.width).toBe(16)
    await notice.getByRole('button', { name: 'Read as text' }).click()
    await expect(page.getByText(plain)).toBeVisible()
    await expect(page.locator(FRAME)).toHaveCount(0)
  })
}
