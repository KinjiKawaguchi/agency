import { mkdirSync } from 'node:fs'
import { expect, test } from '@playwright/test'
import { pageScrollsSideways, resetNode, stickingOut, trackErrors } from './helpers'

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
      await expect(page.getByRole('heading', { level: 1, name: 'Tickets' })).toBeVisible()
      await expect(page.getByText('Sign in with a passkey')).toBeVisible()
      await expect(page.getByText('1 of 3 done')).toBeVisible()
      await expect(page.getByRole('heading', { level: 3, name: 'Deferred' })).toBeVisible()
      expect(await pageScrollsSideways(page)).toBe(false)
      expect(await stickingOut(page)).toEqual([])
      await page.screenshot({ path: `${DIRECTORY}/tickets-${theme}-${viewport.name}.png`, fullPage: true, animations: 'disabled' })
    })
  }
}

test('has no entry in the menu and says so on a node that does not report tickets', async ({ page, request }) => {
  await resetNode(request, {})
  await page.goto('/tickets')
  await expect(page.getByText('This node does not report tickets yet.')).toBeVisible()
  await expect(page.getByRole('link', { name: 'Tickets' })).toHaveCount(0)
})
