import { expect, test } from '@playwright/test'
import { resetNode, trackErrors, waitOnClock } from './helpers'

let errors: () => string[]

test.beforeEach(async ({ page, request }) => {
  await resetNode(request)
  errors = trackErrors(page)
})

test.afterEach(() => {
  expect(errors()).toEqual([])
})

test('overview: every org and team, what needs the viewer first, and a team that cannot be read in its place', async ({ page, request }) => {
  await resetNode(request, { moreOrgs: true, usage: true })
  // The team nobody can read is tried again with backoff before it is called failed; the page's clock is moved on by hand.
  await page.clock.install()
  await page.goto('/overview')
  await expect(page.getByRole('heading', { level: 1, name: 'Overview' })).toBeVisible()
  await expect(page.locator('article.ov-team')).toHaveCount(6)
  await waitOnClock(page, async () => (await page.getByRole('article', { name: 'club/shop' }).getByText('Could not load this team').count()) > 0)
  await expect(page.locator('section.ov-org h2').allTextContents()).resolves.toEqual(['Acme', 'Lab', 'Club', 'Usage limits'])
  const research = page.getByRole('article', { name: 'lab/research' })
  await expect(research).toContainText('3 blocked items')
  await expect(page.getByRole('article', { name: 'lab/notebook' })).toContainText('The team’s node could not be reached')
  await expect(page.getByRole('article', { name: 'club/shop' })).toContainText('Could not load this team')
  await page.getByRole('link', { name: '1 request waits for you' }).click()
  await expect(page).toHaveURL(/\/desk\?team=lab/)
  await expect(page.getByRole('button', { name: 'Remove Notebook' })).toBeVisible()
  await expect(page.getByRole('article').getByRole('heading', { level: 2 })).toHaveText('Publish the notebook under the lab’s name?')
})

test('people and work: who waits on you, work in progress, blocked work, and epic forecasts', async ({ page }) => {
  await page.goto('/people')
  await expect(page.getByRole('heading', { level: 2, name: 'App team' })).toBeVisible()
  const backend = page.locator('article.mate', { hasText: 'Permission prompt' })
  await expect(backend).toContainText('Your turn')
  await expect(backend).toContainText('Waiting for your answer: “Which database should the app use in production?”')
  await expect(page.locator('.work-row', { hasText: 'Store sessions in the database' })).toContainText('Expected around')
  await expect(page.locator('.work-row', { hasText: 'Remove the old export format' })).toContainText('Needs a decision since Nov 23')
  await expect(page.getByRole('img', { name: '1 of 4 done, 1 in progress, 2 blocked' })).toBeVisible()
  await backend.getByRole('link', { name: 'Open decisions' }).click()
  await expect(page).toHaveURL(/\/desk/)
})

test('the old costs address opens the Budget tab, and no page of costs is left', async ({ page }) => {
  await page.goto('/costs')
  await expect(page).toHaveURL(/\/org\?tab=budget$/)
  await expect(page.getByRole('navigation', { name: 'Organization pages' }).getByRole('link', { name: /^(Costs|Evaluation)$/ })).toHaveCount(0)
})

test('switches the language and keeps it across a reload', async ({ page }) => {
  await page.goto('/settings?item=look')
  await page.getByRole('group', { name: 'Language' }).getByRole('button', { name: '日本語' }).click()
  await expect(page.getByRole('heading', { level: 1 })).toHaveText('設定')
  await page.goto('/desk')
  await expect(page.getByRole('heading', { level: 1 })).toHaveText('インボックス')
  await expect(page.getByRole('region', { name: 'インボックス' }).getByRole('heading', { level: 2, name: /判断が必要/ })).toBeVisible()
  await expect(page.locator('html')).toHaveAttribute('lang', 'ja')
  await page.reload()
  await expect(page.getByRole('heading', { level: 1 })).toHaveText('インボックス')
  await expect(page.getByRole('region', { name: 'インボックス' }).getByRole('heading', { level: 2, name: /判断が必要/ })).toBeVisible()
})

test('follows the theme the viewer picks', async ({ page }) => {
  await page.goto('/settings?item=look')
  await page.getByRole('group', { name: 'Theme' }).getByRole('button', { name: 'Dark' }).click()
  await expect(page.locator('html')).toHaveAttribute('data-theme', 'dark')
  const background = await page.evaluate(() => getComputedStyle(document.body).backgroundColor)
  expect(background).toBe('rgb(12, 13, 16)')
})
