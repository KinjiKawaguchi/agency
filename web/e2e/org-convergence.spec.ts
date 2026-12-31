import { mkdirSync } from 'node:fs'
import { expect, test } from '@playwright/test'
import { enrolBrowser, pageScrollsSideways, resetNode, trackErrors, screenshot } from './helpers'

// The versions of the org's definition under the org's tree (agency#4221): every node of the sample, the late one in red, fitted to a wide window and
// to a phone's. The layout that jsdom cannot see, and the screenshots for review.
const DIRECTORY = 'e2e-screenshots'
const WIDTHS = [
  { name: 'wide', width: 1100, height: 1100 },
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

for (const lang of ['en', 'ja'] as const) {
  for (const theme of ['light', 'dark'] as const) {
    for (const width of WIDTHS) {
      test(`each node's version is under the org's tree, the late one in red, in ${lang} ${theme} at ${width.name} width`, async ({ page, request }) => {
        await resetNode(request, { convergence: true, chart: 'sample' })
        await enrolBrowser(page, request)
        await page.setViewportSize({ width: width.width, height: width.height })
        await page.goto(`/org?theme=${theme}&lang=${lang}`)
        const section = page.locator('section.cv')
        await expect(section.locator('.cv-node')).toHaveCount(4)
        const late = section.locator('.cv-node.is-late')
        await expect(late).toHaveCount(1)
        const lateColor = await late.locator('.cv-late').evaluate((element) => getComputedStyle(element).color)
        const plainColor = await section.locator('.cv-newest').evaluate((element) => getComputedStyle(element).color)
        expect(lateColor).not.toBe(plainColor)
        expect(await pageScrollsSideways(page)).toBe(false)
        await section.scrollIntoViewIfNeeded()
        await screenshot(section, { path: `${DIRECTORY}/org-convergence-${lang}-${theme}-${width.name}.png`, animations: 'disabled' })
      })
    }
  }
}

test.describe('while its files come', () => {
  // The service worker would fetch the files itself, past what holds them here.
  test.use({ serviceWorkers: 'block' })

  test('the region has its room from the start: the tree of the next org stays where it is when the files are here', async ({ page, request }) => {
    const files = '**/assets/OrgConvergence-*.js'
    await resetNode(request, { convergence: true, chart: 'sample', moreOrgs: true })
    await enrolBrowser(page, request)
    await page.setViewportSize({ width: 1100, height: 1100 })
    let letThrough = (): void => undefined
    const held = new Promise<void>((resolve) => (letThrough = resolve))
    await page.route(files, async (route) => {
      await held
      await route.continue()
    })
    // The nodes are not heard of either, so that the region is its bars once its files are here.
    await page.route(/\/api\/orgs\/[^/]+\/convergence$/, () => undefined)
    const asked = page.waitForRequest(files)
    await page.goto('/org?lang=en')
    await asked
    await expect(page.getByRole('group', { name: 'Tree of units' }).first()).toBeVisible()
    await page.evaluate(() => document.fonts.ready)
    const next = page.locator('.units-org-name').nth(1)
    const topOf = async (): Promise<number> => (await next.boundingBox())!.y
    const before = await topOf()
    letThrough()
    await expect(page.getByRole('region', { name: 'Versions of the org’s definition' }).first().getByRole('status')).toBeVisible()
    expect(await topOf()).toBeCloseTo(before, 0)
  })
})
