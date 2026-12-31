import { mkdirSync } from 'node:fs'
import { expect, test } from '@playwright/test'
import { openComments, resetNode, screenshot } from './helpers'

// A recent decision opens the request it answered, read only, under what was decided (agency#4664). CI keeps a screenshot of each width in both themes, so
// that a reviewer sees the opened decision on a phone and beside the list.
const DIRECTORY = 'e2e-screenshots'
const WIDTHS = [
  { name: 'phone', width: 390, height: 844 },
  { name: 'wide', width: 1200, height: 900 },
] as const

test.beforeAll(() => mkdirSync(DIRECTORY, { recursive: true }))

for (const width of WIDTHS) {
  for (const theme of ['light', 'dark'] as const) {
    test(`a recent decision opened in ${theme} at ${width.name} width`, async ({ page, request }) => {
      await resetNode(request)
      await page.setViewportSize({ width: width.width, height: width.height })
      await page.goto(`/desk?theme=${theme}&item=decided:e-20261125-0910-0001`)
      const opened = page.getByRole('article', { name: 'Which hosting plan should the landing page use?' })
      await expect(opened).toBeVisible()
      await expect(opened.getByRole('status')).toContainText('Waiting for the team')
      await expect(opened.getByRole('status')).toContainText('Choice: “Free plan”')
      await expect(opened.getByText('The landing page goes live next week.')).toBeVisible()
      await screenshot(page, { path: `${DIRECTORY}/opened-decision-${theme}-${width.name}.png`, fullPage: true, animations: 'disabled' })
      const comments = await openComments(page)
      await expect(comments.getByText('Traffic so far fits the free plan.')).toBeVisible()
    })
  }
}
