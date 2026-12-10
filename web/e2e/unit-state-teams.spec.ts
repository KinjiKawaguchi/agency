import { mkdirSync } from 'node:fs'
import { expect, test } from '@playwright/test'
import { pageScrollsSideways, resetNode, screenshot, stickingOut } from './helpers'

// What the 状態 tab says of a team it could not read as it is: a team that cannot be read is named in one line above the lanes, with a button to read it again; a team shown as a copy
// says how old the copy is. The layout jsdom cannot see, and the captures for review (and the bars that stand for a team still being read).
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
      await page.goto(`/org/acme/app?tab=state&theme=${theme}`)
      const line = page.locator('.us-notice.is-failed')
      await expect(line).toContainText('could not be read, so their agents are not listed')
      await expect(line).toContainText('App')
      await expect(page.getByRole('button', { name: 'Read again' })).toBeVisible()
      expect(await pageScrollsSideways(page)).toBe(false)
      expect(await stickingOut(page)).toEqual([])
      await screenshot(page, { path: `${DIRECTORY}/unit-state-unread-${theme}-${viewport.name}.png`, animations: 'disabled' })
    })

    test(`shows bars where a team still being read will list its agents, in ${theme} at ${viewport.name} width`, async ({ page, request }) => {
      await resetNode(request, { chart: 'sample' })
      await page.route('**/api/orgs/acme/teams/app/view', (route) => route.fulfill({ status: 503, contentType: 'application/json', body: JSON.stringify({ error: 'The board has not been read yet; a refresh was started.' }) }))
      await page.setViewportSize({ width: viewport.width, height: viewport.height })
      await page.goto(`/org/acme/app?tab=state&theme=${theme}`)
      await expect(page.locator('.us-reading .skeleton').first()).toBeVisible()
      await expect(page.getByText('No team of this unit lists a participant.')).toHaveCount(0)
      expect(await pageScrollsSideways(page)).toBe(false)
      expect(await stickingOut(page)).toEqual([])
      await screenshot(page, { path: `${DIRECTORY}/unit-state-reading-${theme}-${viewport.name}.png`, animations: 'disabled' })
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
      await page.goto(`/org/acme/app?tab=state&theme=${theme}`)
      const line = page.locator('.us-notice.is-copy')
      await expect(line).toContainText('Showing a copy of this team from')
      await expect(line).toContainText('connection refused')
      expect(await pageScrollsSideways(page)).toBe(false)
      expect(await stickingOut(page)).toEqual([])
      await screenshot(page, { path: `${DIRECTORY}/unit-state-copy-${theme}-${viewport.name}.png`, animations: 'disabled' })
    })
  }
}
