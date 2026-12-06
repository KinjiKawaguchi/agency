import { mkdirSync } from 'node:fs'
import { expect, test, type Page } from '@playwright/test'
import { pageScrollsSideways, resetNode, stickingOut, trackErrors, screenshot } from './helpers'

// The list beside the open conversation in a real browser: wide, both panes; on a phone, one of them, with the way back to the list; and the space of the right pane is kept
// while the list is read or cannot be.

const DIRECTORY = 'e2e-screenshots'
const VIEWPORTS = [
  { name: 'wide', width: 1280, height: 800 },
  { name: '390', width: 390, height: 800 },
] as const

let errors: () => string[]
test.beforeEach(({ page }) => {
  mkdirSync(DIRECTORY, { recursive: true })
  errors = trackErrors(page)
})
test.afterEach(() => {
  expect(errors()).toEqual([])
})

async function withAgents(page: Page): Promise<void> {
  const agent = (talkWith: string, label: string, team: string, over: object = {}) => ({ org: 'acme', team, teamLabel: team === 'app' ? 'App' : 'Web', talkWith, label, state: 'idle', isAwaitingReply: false, last: { at: new Date(Date.now() - 3_600_000).toISOString(), kind: 'reply' }, ...over })
  await page.route('**/api/conversations', (route) =>
    route.fulfill({ json: { agents: [agent('lead', 'Lead', 'app', { state: 'working' }), agent('swe-1', 'SWE 1', 'app', { isAwaitingReply: true }), agent('designer', 'Designer', 'web')], unavailable: [{ org: 'acme', team: 'ios' }] } }),
  )
}

const box = (page: Page, selector: string) => page.locator(selector).first().boundingBox()

for (const theme of ['light', 'dark'] as const) {
  for (const viewport of VIEWPORTS) {
    test(`shows the list and the choice, then the open conversation beside it, in ${theme} at ${viewport.name} width`, async ({ page, request }) => {
      await resetNode(request, { chart: 'sample', conversations: true })
      await withAgents(page)
      await page.setViewportSize({ width: viewport.width, height: viewport.height })
      await page.goto(`/talk?theme=${theme}`)
      await expect(page.getByRole('list', { name: 'Agents' })).toBeVisible()
      const isWide = viewport.width >= 720
      if (isWide) await expect(page.getByText('Choose a conversation')).toBeVisible()
      else await expect(page.getByText('Choose a conversation')).toBeHidden()
      expect(await pageScrollsSideways(page)).toBe(false)
      await screenshot(page, { path: `${DIRECTORY}/talk-split-nothing-open-${theme}-${viewport.name}.png`, animations: 'disabled' })

      await page.getByRole('link', { name: 'Open the conversation with Lead' }).click()
      await expect(page.getByRole('heading', { level: 1, name: 'Lead' })).toBeVisible()
      if (isWide) {
        await expect(page.getByRole('list', { name: 'Agents' })).toBeVisible()
        await expect(page.getByRole('link', { name: 'Open the conversation with Lead' })).toHaveAttribute('aria-current', 'page')
      } else {
        await expect(page.getByRole('list', { name: 'Agents' })).toBeHidden()
      }
      expect(await pageScrollsSideways(page)).toBe(false)
      expect(await stickingOut(page)).toEqual([])
      await screenshot(page, { path: `${DIRECTORY}/talk-split-open-${theme}-${viewport.name}.png`, animations: 'disabled' })
    })

    test(`says the list could not be read, in its own pane, with the right pane's space kept, in ${theme} at ${viewport.name} width`, async ({ page, request }) => {
      await resetNode(request, { chart: 'sample', conversations: true })
      await page.route('**/api/conversations', (route) => route.fulfill({ status: 400, json: { error: 'The node did not understand the read.' } }))
      await page.setViewportSize({ width: viewport.width, height: viewport.height })
      await page.goto(`/talk?theme=${theme}`)
      const alert = page.getByRole('alert')
      // A refusal that another try would not change is told at once; a node that is down is tried again for half a minute first, with the skeleton in the list's place.
      await expect(alert).toBeVisible()
      await expect(alert.getByRole('button', { name: 'Read again' })).toBeVisible()
      await expect(page.getByText('Choose a conversation')).toBeHidden()
      if (viewport.width >= 720) expect((await box(page, '.talk-detail'))?.width ?? 0).toBeGreaterThan(400)
      await screenshot(page, { path: `${DIRECTORY}/talk-split-unreadable-${theme}-${viewport.name}.png`, animations: 'disabled' })
    })
  }
}

test('keeps the open conversation when the window changes between wide and a phone, and shows the way back only on a phone', async ({ page, request }) => {
  await resetNode(request, { chart: 'sample', conversations: true })
  await withAgents(page)
  await page.setViewportSize({ width: 1280, height: 800 })
  await page.goto('/talk/acme/app/lead')
  await expect(page.getByRole('heading', { level: 1, name: 'Lead' })).toBeVisible()
  const back = page.locator('.talk-detail .talk-back')
  await expect(back).toBeHidden()
  await expect(page.getByRole('list', { name: 'Agents' })).toBeVisible()
  await page.setViewportSize({ width: 390, height: 800 })
  await expect(page.getByRole('heading', { level: 1, name: 'Lead' })).toBeVisible()
  await expect(back).toBeVisible()
  await expect(page.getByRole('list', { name: 'Agents' })).toBeHidden()
  await back.click()
  await expect(page.getByRole('list', { name: 'Agents' })).toBeVisible()
  await expect(page.getByRole('heading', { level: 1, name: 'Lead' })).toBeHidden()
  await page.setViewportSize({ width: 1280, height: 800 })
  await expect(page.getByText('Choose a conversation')).toBeVisible()
})
