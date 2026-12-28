import { mkdirSync } from 'node:fs'
import { expect, test } from '@playwright/test'
import { pageScrollsSideways, resetNode, screenshot, stickingOut } from './helpers'

// What a unit's page says of a team whose blocked work it could not read as it is: a team that cannot be read is named, with a button to read it again; a team shown as a copy says how old
// the copy is. The layout jsdom cannot see, and the captures for review.
const DIRECTORY = 'e2e-screenshots'
const VIEWPORTS = [
  { name: 'wide', width: 1280, height: 900 },
  { name: 'phone', width: 375, height: 800 },
] as const

test.beforeAll(() => mkdirSync(DIRECTORY, { recursive: true }))

for (const theme of ['light', 'dark'] as const) {
  for (const viewport of VIEWPORTS) {
    test(`says a team that cannot be read, in ${theme} at ${viewport.name} width`, async ({ page, request }) => {
      await resetNode(request, { chart: 'sample' })
      await page.route('**/api/orgs/acme/teams/app/view', (route) => route.fulfill({ status: 404, contentType: 'application/json', body: JSON.stringify({ error: 'No such team.' }) }))
      await page.setViewportSize({ width: viewport.width, height: viewport.height })
      await page.goto(`/org/acme/app?theme=${theme}`)
      const line = page.locator('.unit-blocked-notice.is-failed')
      await expect(line).toContainText('could not be read, so their blocked work is not here')
      await expect(line).toContainText('App')
      await expect(page.getByRole('button', { name: 'Read again' })).toBeVisible()
      expect(await pageScrollsSideways(page)).toBe(false)
      expect(await stickingOut(page)).toEqual([])
      await screenshot(page, { path: `${DIRECTORY}/unit-blocked-unread-${theme}-${viewport.name}.png`, animations: 'disabled' })
    })

    test(`says in the unit's name line that a team is still being read, and moves nothing once it has answered, in ${theme} at ${viewport.name} width`, async ({ page, request }) => {
      await resetNode(request, { chart: 'sample' })
      let release = () => {}
      const held = new Promise<void>((resolve) => {
        release = resolve
      })
      // The team answers when the test lets it, with nothing blocked, so that no row comes under the tabs.
      await page.route('**/api/orgs/acme/teams/app/view', async (route) => {
        await held
        const answer = await route.fetch()
        const body = (await answer.json()) as { view: { work: Array<{ blocked?: unknown }> } }
        await route.fulfill({ response: answer, json: { ...body, view: { ...body.view, work: body.view.work.map(({ blocked: _, ...item }) => item) } } })
      })
      await page.setViewportSize({ width: viewport.width, height: viewport.height })
      await page.goto(`/org/acme/app?theme=${theme}`)
      const reading = page.locator('.unit-head .unit-blocked-reading')
      await expect(reading).toBeVisible()
      const tabs = page.getByRole('navigation', { name: 'Pages of App' })
      await expect(tabs).toBeVisible()
      const before = (await tabs.boundingBox())!
      expect(await pageScrollsSideways(page)).toBe(false)
      expect(await stickingOut(page)).toEqual([])
      await screenshot(page, { path: `${DIRECTORY}/unit-blocked-reading-${theme}-${viewport.name}.png`, animations: 'disabled' })
      release()
      await expect(reading).toHaveCount(0)
      expect((await tabs.boundingBox())!.y).toBeCloseTo(before.y, 0)
    })

    test(`says how old a copied team is, in ${theme} at ${viewport.name} width`, async ({ page, request }) => {
      await resetNode(request, { chart: 'sample' })
      // The node serves its own copy of the team's view: the answer is the same, marked as a copy that could not be refreshed.
      await page.route('**/api/orgs/acme/teams/app/view', async (route) => {
        const answer = (await (await route.fetch()).json()) as Record<string, unknown>
        const when = Date.now()
        const source = { kind: 'replica', fetchedAt: new Date(when - 90 * 60_000).toISOString(), triedAt: new Date(when - 5 * 60_000).toISOString(), error: 'connection refused' }
        await route.fulfill({ status: 200, contentType: 'application/json', body: JSON.stringify({ ...answer, source }) })
      })
      await page.setViewportSize({ width: viewport.width, height: viewport.height })
      await page.goto(`/org/acme/app?theme=${theme}`)
      const line = page.locator('.unit-blocked-notice.is-copy')
      await expect(line).toContainText('Showing a copy of this team from')
      await expect(line).toContainText('connection refused')
      expect(await pageScrollsSideways(page)).toBe(false)
      expect(await stickingOut(page)).toEqual([])
      await screenshot(page, { path: `${DIRECTORY}/unit-blocked-copy-${theme}-${viewport.name}.png`, animations: 'disabled' })
    })
  }
}
