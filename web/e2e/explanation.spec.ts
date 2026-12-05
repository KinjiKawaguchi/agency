import { mkdirSync } from 'node:fs'
import { expect, test } from '@playwright/test'
import { pageScrollsSideways, resetNode, screenshot } from './helpers'

// A request that carries an explanation is drawn as the author wrote it: the summary, the background and the parts, in the first post of the open request. CI keeps a screenshot of
// each width in both themes, so that a reviewer sees how the parts lay out on a phone, a wide screen and a very wide one.
const DIRECTORY = 'e2e-screenshots'
const WIDTHS = [
  { name: 'phone', width: 390, height: 844 },
  { name: 'wide', width: 1000, height: 900 },
  { name: 'very-wide', width: 1500, height: 1000 },
] as const

test.beforeAll(() => mkdirSync(DIRECTORY, { recursive: true }))

for (const width of WIDTHS) {
  for (const theme of ['light', 'dark'] as const) {
    test(`the explanation of a request in ${theme} at ${width.name} width`, async ({ page, request }) => {
      await resetNode(request, { richRequests: true })
      await page.setViewportSize({ width: width.width, height: width.height })
      await page.goto(`/desk?theme=${theme}&item=acme:app:r-20261124-113000-c3d4`)
      const body = page.locator('.inbox-post.is-first .inbox-explanation')
      await expect(body).toBeVisible()
      await expect(body.getByText('Decide whether a second frontend agent works on the web client for two weeks.')).toBeVisible()
      await expect(body.getByRole('table')).toBeVisible()
      // The layout holds, and nothing the author wrote is a link.
      expect(await pageScrollsSideways(page)).toBe(false)
      await expect(body.locator('a')).toHaveCount(0)
      await body.scrollIntoViewIfNeeded()
      await screenshot(page, { path: `${DIRECTORY}/explanation-${theme}-${width.name}.png`, fullPage: true, animations: 'disabled' })
    })
  }
}
