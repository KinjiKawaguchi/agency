import { mkdirSync } from 'node:fs'
import { expect, test } from '@playwright/test'
import { enrolBrowser, pageScrollsSideways, resetNode, trackErrors, screenshot } from './helpers'

// The org's tree with every unit of the sample, fitted to a wide window and to a phone's: the layout that jsdom cannot see, and the screenshots for review.
// It runs beside the load test in each of the readings that a release is judged by (scripts/ci/judge_load.py), so its work stays as it is: nine tests, eight of them a
// drawing of the page with a picture. A test of something else about the tree belongs in another file.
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
      test(`the org's units stand in its tree, the org's own row the strongest, in ${lang} ${theme} at ${width.name} width`, async ({ page, request }) => {
        await resetNode(request, { chart: 'sample' })
        await enrolBrowser(page, request)
        await page.setViewportSize({ width: width.width, height: width.height })
        await page.goto(`/org?theme=${theme}&lang=${lang}`)
        const tree = page.locator('.unit-tree')
        await expect(tree.locator('.org-row')).toHaveCount(1)
        const product = tree.locator('[data-row]').filter({ has: page.getByRole('button', { name: /^Product/ }) }).first()
        await expect(product).toBeVisible()
        const leftOf = async (name: string): Promise<number> => (await tree.locator('.unit-name', { hasText: new RegExp(`^${name}$`) }).first().boundingBox())!.x
        expect(await leftOf('Acme')).toBeLessThan(await leftOf('Product'))
        expect(await leftOf('Product')).toBeLessThan(await leftOf('Development'))
        expect(await pageScrollsSideways(page)).toBe(false)
        await tree.scrollIntoViewIfNeeded()
        await screenshot(tree, { path: `${DIRECTORY}/org-tree-${lang}-${theme}-${width.name}.png`, animations: 'disabled' })
      })
    }
  }
}

test.describe('while one of several organizations is read', () => {
  // The service worker would ask for the chart itself, past what holds it here.
  test.use({ serviceWorkers: 'block' })

  test('it has its room from the start: it stays where it is when its answer is here', async ({ page, request }) => {
    const chart = '**/api/orgs/lab/chart'
    await resetNode(request, { chart: 'sample', moreOrgs: true })
    await enrolBrowser(page, request)
    await page.setViewportSize({ width: 1100, height: 1100 })
    let letThrough = (): void => undefined
    const held = new Promise<void>((resolve) => (letThrough = resolve))
    await page.route(chart, async (route) => {
      await held
      await route.continue()
    })
    const asked = page.waitForRequest(chart)
    await page.goto('/org?lang=en')
    await asked
    await expect(page.getByRole('group', { name: 'Tree of units' }).first()).toBeVisible()
    await page.evaluate(() => document.fonts.ready)
    const lab = page.getByRole('region', { name: 'Lab', exact: true })
    await expect(lab.getByRole('status')).toBeVisible()
    const topOf = async (): Promise<number> => (await lab.boundingBox())!.y
    const before = await topOf()
    letThrough()
    await expect(lab.getByRole('button', { name: /^Research/ })).toBeVisible()
    expect(await topOf()).toBeCloseTo(before, 0)
  })
})
