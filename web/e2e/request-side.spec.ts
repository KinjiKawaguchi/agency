import { expect, test, type Page } from '@playwright/test'
import { enrolBrowser, pageScrollsSideways, resetNode, trackErrors } from './helpers'

/** Match the team’s participant by the node's agent id. Its question is about the task app#12. */
async function team(page: Page) {
  await page.route(/\/api\/orgs\/acme\/teams\/app\/view(\?.*)?$/, async (route) => {
    const answer = await (await route.fetch()).json()
    await route.fulfill({ json: { ...answer, agentParties: [{ name: 'backend', id: 'app-lead' }] } })
  })
}

const wide = { width: 1280, height: 900 }
const phone = { width: 390, height: 820 }
const profile = '/org/acme/app?person=app-lead'

for (const viewport of [wide, phone]) {
  test(`a request opens from the agent and closes on Back at ${viewport.width}px`, async ({ page, request }) => {
    const errors = trackErrors(page)
    await resetNode(request, { chart: 'sample', tickets: true, conversations: true })
    await team(page)
    await enrolBrowser(page, request)
    await page.setViewportSize(viewport)
    await page.goto(profile)
    const card = page.locator('.who-card-asks').filter({ hasText: 'Which database' })
    const link = card.getByRole('link', { name: 'Reply' })
    await link.click()
    await expect(page).toHaveURL(/person=app-lead&request=acme%3Aapp%3Ar-/)
    const side = page.locator('.request-side')
    await expect(side.getByRole('heading', { name: /Which database/ })).toBeVisible()
    await expect(side.getByRole('checkbox').first()).toBeVisible()
    expect(await pageScrollsSideways(page)).toBe(false)
    expect(await side.evaluate((element) => Math.round(element.getBoundingClientRect().width))).toBe(viewport === phone ? await page.evaluate(() => document.documentElement.clientWidth) : 360)
    await expect(link).toHaveCount(0)
    if (viewport === phone) await expect(card).toBeHidden()
    else await expect(card).toBeVisible()
    await page.goBack()
    await expect(side).toHaveCount(0)
    await expect(page).toHaveURL(new RegExp('person=app-lead$'))
    await expect(link).toBeVisible()
    expect(errors()).toEqual([])
  })
}

test('a request related to a task previews before it opens and leaves the task on Back', async ({ page, request }) => {
  await resetNode(request, { chart: 'sample', tickets: true })
  await page.setViewportSize(wide)
  await page.goto('/org/acme/app?tab=tasks&task=app%2Fapp%2312&heldBy=app-lead')
  const link = page.locator('.ut-detail .request-line-link').first()
  await link.hover()
  await expect(page.locator('.request-preview')).toBeVisible()
  const preview = page.locator('.request-preview')
  await expect.poll(async () => (await preview.boundingBox())?.x).toBeGreaterThan(wide.width / 2)
  await preview.getByRole('link').click()
  await expect(page.locator('.request-side')).toBeVisible()
  await page.keyboard.press('Escape')
  await expect(page.locator('.request-side')).toHaveCount(0)
  await expect(link).toBeVisible()
})

test('the reply on a name card keeps the unit in place', async ({ page, request }) => {
  await resetNode(request, { chart: 'sample' })
  await team(page)
  await page.setViewportSize(phone)
  await page.goto('/org/acme/app')
  const opener = page.locator('.unit-answers').getByRole('button', { name: 'App lead' })
  await opener.click()
  await page.locator('.who-card-asks a').first().click()
  await expect(page.locator('.request-side h2')).toContainText('Which database')
  await page.locator('.request-side').getByRole('button', { name: 'Close the request' }).click()
  await expect(opener).toBeVisible()
})

test('a local reference in a message opens beside it, then leads to the same request alone in the inbox', async ({ page, request }) => {
  await resetNode(request, { conversations: true })
  const item = 'acme:app:r-20261124-110000-a1b2'
  await page.route('**/api/orgs/acme/teams/app/conversations/lead', async (route) => {
    const answer = await (await route.fetch()).json()
    const entries = answer.entries.map((entry: { kind: string }) => entry.kind === 'reply' ? { ...entry, text: 'See /desk?item=' + item } : entry)
    await route.fulfill({ json: { ...answer, entries } })
  })
  await page.setViewportSize(wide)
  await page.goto('/talk/acme/app/lead')
  const link = page.locator('.talk-thread .request-line-link').first()
  await link.hover()
  await expect(page.locator('.request-preview')).toBeVisible()
  await link.press('Enter')
  await expect(page.locator('.request-side h2')).toContainText('Which database')
  await page.locator('.request-side').getByRole('link', { name: 'Open in inbox' }).click()
  await expect(page).toHaveURL('/desk?item=' + encodeURIComponent(item))
  await expect(page.locator('.inbox-item.is-request h2')).toContainText('Which database')
  await expect(page.locator('.request-side')).toHaveCount(0)
})
