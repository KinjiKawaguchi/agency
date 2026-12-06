import { mkdirSync } from 'node:fs'
import { expect, test } from '@playwright/test'
import { pageScrollsSideways, resetNode, stickingOut, trackErrors, screenshot } from './helpers'

const DIRECTORY = 'e2e-screenshots'
const VIEWPORTS = [
  { name: 'desktop', width: 1280, height: 900 },
  { name: 'phone', width: 390, height: 844 },
] as const

let errors: () => string[]

test.beforeEach(({ page }) => {
  mkdirSync(DIRECTORY, { recursive: true })
  errors = trackErrors(page)
})

test.afterEach(() => {
  expect(errors()).toEqual([])
})

for (const theme of ['light', 'dark'] as const) {
  for (const viewport of VIEWPORTS) {
    test(`shows the owner every epic with its children and the tickets in no epic, by priority, in ${theme} at ${viewport.name} width`, async ({ page, request }) => {
      await resetNode(request, { tickets: true })
      await page.setViewportSize({ width: viewport.width, height: viewport.height })
      await page.goto(`/tickets?theme=${theme}`)
      await expect(page.getByRole('heading', { level: 1, name: 'Tasks' })).toBeVisible()
      await expect(page.getByText('Sign in with a passkey')).toBeVisible()
      await expect(page.getByText('1 of 3 done')).toBeVisible()
      await expect(page.getByRole('heading', { level: 3, name: 'Deferred' })).toBeVisible()
      expect(await pageScrollsSideways(page)).toBe(false)
      expect(await stickingOut(page)).toEqual([])
      await screenshot(page, { path: `${DIRECTORY}/tickets-${theme}-${viewport.name}.png`, fullPage: true, animations: 'disabled' })
    })
  }
}

for (const theme of ['light', 'dark'] as const) {
  test(`draws the open tickets in no epic and folds the thousands done, in ${theme}`, async ({ page, request }) => {
    await resetNode(request, { tickets: true })
    // The node's answer with 2,445 made-up tickets in no epic, 2,424 of them done: what an org with a long history sends.
    await page.route('**/api/orgs/*/tickets', async (route) => {
      const answer = (await (await route.fetch()).json()) as { teams: Array<{ withoutEpic: unknown[] }> }
      const made = (count: number, status: string, prefix: string) =>
        Array.from({ length: count }, (_, index) => ({ ref: `${prefix}#${index + 1}`, title: `${prefix} ticket ${index + 1}`, status, team: 'App', pullRequests: [] }))
      const open = [...made(8, 'backlog', 'b'), ...made(7, 'next', 'n'), ...made(4, 'inProgress', 'p'), ...made(2, 'release', 'r')]
      await route.fulfill({ json: { ...answer, teams: answer.teams.map((team) => ({ ...team, withoutEpic: [...open, ...made(2_424, 'done', 'd')] })) } })
    })
    await page.goto(`/tickets?theme=${theme}`)
    const loose = page.getByRole('region', { name: 'Tasks in no project' })
    await expect(loose.getByText('Done (2,424)')).toBeVisible()
    await expect(loose.locator('li.tk-ticket')).toHaveCount(21)
    expect(await pageScrollsSideways(page)).toBe(false)
    await screenshot(page, { path: `${DIRECTORY}/tickets-folded-${theme}.png`, fullPage: true, animations: 'disabled' })
    const fold = loose.locator('details', { hasText: 'Done (2,424)' })
    await fold.getByText('Done (2,424)').click()
    await expect(loose.locator('li.tk-ticket')).toHaveCount(21 + 2_424)
    // Open on the screen, not only rows in the page.
    await expect(fold).toHaveAttribute('open', '')
    await expect(fold.getByText('d ticket 1', { exact: true })).toBeVisible()
    await fold.getByText('Done (2,424)').click()
    await expect(fold).not.toHaveAttribute('open')
    await expect(loose.locator('li.tk-ticket')).toHaveCount(21)
  })
}

test('has no entry in the menu and says so on a node that does not report tickets', async ({ page, request }) => {
  await resetNode(request, {})
  await page.goto('/tickets')
  await expect(page.getByText('This node does not report tasks yet.')).toBeVisible()
  await expect(page.getByRole('link', { name: 'Tasks' })).toHaveCount(0)
})
