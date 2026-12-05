import { mkdirSync } from 'node:fs'
import { expect, test, type Page } from '@playwright/test'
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

/** The mock node's evaluation answer with pull requests without a team: two repositories that teams share, the first team listing them. */
async function withPullRequestsWithoutTeam(page: Page): Promise<void> {
  const counts = (feat: number, fix: number, chore: number) => ({ feat, fix, refactor: 0, docs: 0, test: 0, chore, other: 0 })
  const repositories = [
    { repo: 'acme/app', merged: counts(1, 2, 0), reverts: 1 },
    { repo: 'acme/site', merged: counts(0, 0, 3), reverts: 0 },
  ]
  await page.route('**/api/orgs/*/evaluation*', async (route) => {
    const answer = await route.fetch()
    const body = (await answer.json()) as { teams: Array<Record<string, unknown>>; withoutTeam?: unknown }
    const first = body.teams[0]
    if (first !== undefined) first.withoutTeam = repositories
    body.withoutTeam = { merged: counts(1, 2, 3), reverts: 1, byRepository: repositories }
    await route.fulfill({ response: answer, json: body })
  })
}

for (const theme of ['light', 'dark'] as const) {
  for (const viewport of VIEWPORTS) {
    test(`shows the org's pull requests without a team after the teams, in ${theme} at ${viewport.name} width`, async ({ page, request }) => {
      await resetNode(request, { evaluation: true })
      await withPullRequestsWithoutTeam(page)
      await page.setViewportSize({ width: viewport.width, height: viewport.height })
      await page.goto(`/evaluation?theme=${theme}`)
      const section = page.getByRole('region', { name: 'Pull requests without a team' })
      await expect(section.getByRole('row', { name: /All repositories/ })).toBeVisible()
      await expect(page.getByText(/more merged in this team’s repositories with no team/)).toBeVisible()
      expect(await pageScrollsSideways(page)).toBe(false)
      expect(await stickingOut(page)).toEqual([])
      await screenshot(page, { path: `${DIRECTORY}/evaluation-without-team-${theme}-${viewport.name}.png`, fullPage: true, animations: 'disabled' })
    })
  }
}
