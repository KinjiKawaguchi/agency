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

/** The list of agents the node gives: the chart's App lead, and the app team's Backend, which its view gives a `talkWith`. */
async function withTalkableAgents(page: Page): Promise<void> {
  const agent = (talkWith: string, label: string, orgAgent?: string) => ({ org: 'acme', team: 'app', teamLabel: 'App', talkWith, label, isAwaitingReply: false, ...(orgAgent === undefined ? {} : { orgAgent }) })
  await page.route('**/api/conversations', (route) => route.fulfill({ json: { agents: [agent('lead', 'App lead', 'app-lead'), agent('swe-1', 'Backend')], unavailable: [] } }))
  await page.route('**/api/orgs/acme/teams/app/view', async (route) => {
    const answer = await route.fetch()
    const body = (await answer.json()) as { view: { people: Array<Record<string, unknown>> } }
    body.view.people = body.view.people.map((person) => (person.id === 'backend' ? { ...person, talkWith: 'swe-1' } : person))
    await route.fulfill({ response: answer, json: body })
  })
}

for (const theme of ['light', 'dark'] as const) {
  for (const viewport of VIEWPORTS) {
    test(`offers Talk to as a speech-bubble icon on the org chart's agent card, in ${theme} at ${viewport.name} width`, async ({ page, request }) => {
      await resetNode(request, { chart: 'sample', conversations: true })
      await withTalkableAgents(page)
      await page.setViewportSize({ width: viewport.width, height: viewport.height })

      await page.goto(`/org?theme=${theme}`)
      const chartLink = page.getByRole('link', { name: 'Talk to App lead' }).first()
      await expect(chartLink).toBeVisible()
      await expect(page.getByRole('link', { name: 'Talk to Development lead' })).toHaveCount(0)
      expect(await pageScrollsSideways(page)).toBe(false)
      expect(await stickingOut(page)).toEqual([])
      await screenshot(page, { path: `${DIRECTORY}/talk-from-chart-${theme}-${viewport.name}.png`, fullPage: true, animations: 'disabled' })

      // The conversation opens in the talk window and the page stays where it is; the same link, asked for in another tab, is the conversation's page.
      await expect(chartLink).toHaveAttribute('href', '/talk/acme/app/lead')
      await chartLink.click()
      await expect(page.getByRole(viewport.name === 'phone' ? 'dialog' : 'complementary', { name: 'Talk' })).toBeVisible()
      await expect(page).toHaveURL(/\/org\?theme=/)
    })
  }
}

test('Talk to is a speech-bubble icon with no word on the screen, 44px across at a desktop’s width and on a phone', async ({ page, request }) => {
  await resetNode(request, { chart: 'sample', conversations: true })
  await withTalkableAgents(page)
  for (const width of [1280, 375]) {
    await page.setViewportSize({ width, height: 900 })
    for (const [path, name] of [['/org', 'Talk to App lead'], ['/org/acme/app?person=app-lead', 'Talk to App lead'], ['/org/acme/app', 'Talk to Backend']] as const) {
      await page.goto(path)
      const links = page.getByRole('link', { name })
      await expect(links.first()).toBeVisible()
      for (const link of await links.all()) {
        const box = (await link.boundingBox())!
        expect(box.width, `${path} at ${width}px wide`).toBeGreaterThanOrEqual(44)
        expect(box.height, `${path} at ${width}px wide`).toBeGreaterThanOrEqual(44)
        await expect(link, `${path} at ${width}px wide`).toHaveAttribute('title', name)
        await expect(link, `${path} at ${width}px wide`).toHaveText('')
      }
    }
  }
})
