import { mkdirSync } from 'node:fs'
import { expect, test } from '@playwright/test'
import { enrolBrowser, pageScrollsSideways, resetNode, stickingOut, trackErrors, screenshot } from './helpers'

// A message the node holds as expired or refused, and one whose sending stopped on this device, with their one word to send again: in a real browser, in both themes and widths.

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

for (const theme of ['light', 'dark'] as const) {
  for (const viewport of VIEWPORTS) {
    test(`sends a held message again from its row and a stopped one from its row, in ${theme} at ${viewport.name} width`, async ({ page, request }) => {
      await resetNode(request, { chart: 'sample', conversations: true })
      await page.route('**/api/orgs/acme/teams/app/messages', (route) => route.fulfill({ status: 403, json: { error: 'only the owner writes to its agents' } }))
      await page.setViewportSize({ width: viewport.width, height: viewport.height })
      await enrolBrowser(page, request)
      await page.goto(`/talk/acme/app/lead?theme=${theme}`)
      const thread = page.getByRole('list', { name: 'Conversation with Lead' })
      const expired = thread.getByRole('listitem').filter({ hasText: 'Stop the release.' })
      await expect(expired.getByRole('button', { name: 'Write again' })).toBeVisible()
      const why = expired.getByRole('button', { name: 'Not delivered.' })
      await why.click()
      await expect(expired.getByText('It expired before the agent took it.')).toBeVisible()
      await page.keyboard.press('Escape')
      await expect(why).toHaveAttribute('aria-expanded', 'false')
      await expired.scrollIntoViewIfNeeded()
      await screenshot(page, { path: `${DIRECTORY}/talk-resend-held-${theme}-${viewport.name}.png`, animations: 'disabled' })
      await expired.getByRole('button', { name: 'Write again' }).click()
      await expect(page.getByRole('textbox', { name: 'Message to Lead' })).toHaveValue('Stop the release.')

      await page.getByRole('button', { name: /^Send \(/ }).click()
      const stopped = thread.getByRole('listitem').filter({ hasText: 'The node does not allow this.' })
      await expect(stopped.getByRole('button', { name: 'Not sent', exact: true })).toBeVisible()
      await expect(stopped.getByRole('button', { name: 'Send again' })).toBeVisible()
      await expect(stopped.getByRole('button', { name: 'Discard' })).toBeVisible()
      expect(await pageScrollsSideways(page)).toBe(false)
      expect(await stickingOut(page)).toEqual([])
      await stopped.scrollIntoViewIfNeeded()
      await screenshot(page, { path: `${DIRECTORY}/talk-resend-stopped-${theme}-${viewport.name}.png`, animations: 'disabled' })
    })
  }
}
