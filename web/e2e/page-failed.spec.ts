import { expect, test } from '@playwright/test'
import { resetNode, showFirstRequest, PROPOSAL_AT } from './helpers'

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
