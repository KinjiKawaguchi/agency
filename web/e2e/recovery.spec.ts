import { mkdirSync } from 'node:fs'
import { expect, test } from '@playwright/test'
import { pageScrollsSideways, resetNode, trackErrors, screenshot } from './helpers'

const DIRECTORY = 'e2e-screenshots'
const VIEWPORTS = [
  { name: 'desktop', width: 1280, height: 900 },
  { name: 'phone', width: 390, height: 844 },
] as const

let errors: () => string[]

test.beforeEach(async ({ page, request }) => {
  mkdirSync(DIRECTORY, { recursive: true })
  await resetNode(request, { recovery: true })
  errors = trackErrors(page)
})

test.afterEach(() => {
  expect(errors()).toEqual([])
})

for (const theme of ['light', 'dark'] as const) {
  for (const viewport of VIEWPORTS) {
    test(`a recovery that waits is at the top of the desk, in ${theme} at ${viewport.name} width`, async ({ page }) => {
      await page.setViewportSize({ width: viewport.width, height: viewport.height })
      await page.goto(`/desk?theme=${theme}`)
      const notice = page.getByRole('alert', { name: 'Recovery of an org' })
      await expect(page.locator('.desk-pile .recovery-notice')).toBeVisible()
      await expect(page.locator('.inbox-search input')).toBeVisible()
      const top = async (selector: string) => page.locator(selector).evaluate((el) => el.getBoundingClientRect().top)
      expect(await top('.inbox-head')).toBeLessThan(await top('.recovery-notice'))
      expect(await top('.recovery-notice')).toBeLessThan(await top('.inbox-search'))
      await expect(notice).toBeVisible()
      await expect(notice).toContainText('A recovery of Acme was started.')
      await expect(notice.getByText(/^The recovery can be finished from .+\.$/)).toBeVisible()
      await expect(notice).toContainText('agency root-cancel-recovery --org acme')
      await expect(notice.getByRole('button')).toHaveCount(0)
      expect(await pageScrollsSideways(page)).toBe(false)
      await screenshot(page, { path: `${DIRECTORY}/recovery-${theme}-${viewport.name}.png`, animations: 'disabled' })
    })
  }
}
