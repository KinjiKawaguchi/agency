import { expect, test, type Page } from '@playwright/test'
import { convergenceWith, manyLate } from '../src/test/nodesBehind'
import { HAIR, pageScrollsSideways, resetNode, stickingOut } from './helpers'

// The nodes that are behind on the changes of an organization stand in one line for the node's owner, in the inbox and in the settings of the organization.

// The service worker would answer the reads itself, past what changes them here.
test.use({ serviceWorkers: 'block' })

const PLACES = [
  { where: 'the inbox', path: '/desk', lineOf: (page: Page) => page.locator('.inbox-notices') },
  { where: 'the settings of the organization', path: '/org/acme?settings=true', lineOf: (page: Page) => page.getByRole('article', { name: 'Acme settings' }).getByRole('status').filter({ hasText: 'behind' }) },
]
const MANY = /^\d+ nodes are behind on the organization’s changes$/

const withNodes = (page: Page, count: number) => page.route('**/api/orgs/acme/convergence', (route) => route.fulfill({ json: convergenceWith(manyLate(count)) }))

for (const { where, path, lineOf } of PLACES) {
  for (const { width, height } of [{ width: 390, height: 844 }, { width: 1280, height: 900 }]) {
    test(`says forty nodes in a line as high as the one for three, and no higher than that for one, in ${where}, at ${width}px`, async ({ page, request }) => {
      await resetNode(request, { chart: 'sample', convergence: true })
      await page.setViewportSize({ width, height })
      const heights: number[] = []
      for (const count of [1, 3, 40]) {
        await page.unrouteAll({ behavior: 'ignoreErrors' })
        await withNodes(page, count)
        await page.goto(path)
        await expect(lineOf(page)).toContainText(count === 1 ? 'Node 1 has been behind' : `${count} nodes are behind`)
        heights.push((await lineOf(page).boundingBox())!.height)
        expect(await pageScrollsSideways(page)).toBe(false)
        expect(await stickingOut(page)).toEqual([])
      }
      // The name and the time of a single one may take more rows of text on a phone.
      expect(heights[2]).toBeCloseTo(heights[1]!, 1)
      expect(heights[1]).toBeLessThanOrEqual(heights[0]! + HAIR)
    })

    test(`opens the forty in a list that scrolls in itself, with what follows in sight, in ${where}, at ${width}px`, async ({ page, request }) => {
      await resetNode(request, { chart: 'sample', convergence: true })
      await page.setViewportSize({ width, height })
      await withNodes(page, 40)
      await page.goto(path)
      await lineOf(page).getByRole('button', { name: MANY }).click()
      const card = page.getByRole('dialog', { name: 'About the nodes' })
      await expect(card).toBeVisible()
      await expect.poll(async () => (await card.boundingBox())!.height).toBeLessThanOrEqual(Math.min(320, height / 2) + HAIR)
      const last = card.getByRole('button', { name: /^Node 40/ })
      const follows = card.getByText('Until they catch up, their teams run by the older members and permissions.')
      await expect(last).not.toBeInViewport()
      await expect(follows).toBeInViewport({ ratio: 1 })
      await card.hover()
      await page.mouse.wheel(0, 5000)
      await expect(last).toBeInViewport({ ratio: 1 })
      await expect(follows).toBeInViewport({ ratio: 1 })
    })
  }
}

test('keeps its distance from the settings under it', async ({ page, request }) => {
  await resetNode(request, { chart: 'sample', convergence: true })
  await withNodes(page, 3)
  await page.goto(PLACES[1]!.path)
  const line = (await PLACES[1]!.lineOf(page).boundingBox())!
  const next = (await page.getByRole('article', { name: 'Acme settings' }).getByRole('heading', { name: 'Team', exact: true }).boundingBox())!
  expect(next.y - line.y - line.height).toBeGreaterThanOrEqual(20)
})

test('goes by the keys alone: open the list, unfold a node, and close it again', async ({ page, request }) => {
  await resetNode(request, { chart: 'sample', convergence: true })
  await withNodes(page, 3)
  await page.goto('/desk')
  const line = page.getByRole('button', { name: MANY })
  await line.focus()
  await page.keyboard.press('Enter')
  const card = page.getByRole('dialog', { name: 'About the nodes' })
  await expect(card).toBeVisible()
  await page.keyboard.press('Tab')
  const first = card.getByRole('button', { name: /^Node 1/ })
  await expect(first).toBeFocused()
  await page.keyboard.press('Enter')
  await expect(first).toHaveAttribute('aria-expanded', 'true')
  await page.keyboard.press('Escape')
  await expect(card).toBeHidden()
  await expect(line).toBeFocused()
})

test.describe('by touch', () => {
  test.use({ hasTouch: true, viewport: { width: 390, height: 844 } })

  test('opens the list and unfolds a node', async ({ page, request }) => {
    await resetNode(request, { chart: 'sample', convergence: true })
    await withNodes(page, 3)
    await page.goto('/desk')
    await page.getByRole('button', { name: MANY }).tap()
    const row = page.getByRole('dialog', { name: 'About the nodes' }).getByRole('button', { name: /^Node 2/ })
    await expect.poll(async () => (await row.boundingBox())!.height).toBeGreaterThanOrEqual(44)
    await row.tap()
    await expect(row).toHaveAttribute('aria-expanded', 'true')
  })
})

test('says nothing while every node is up to date', async ({ page, request }) => {
  await resetNode(request, { chart: 'sample', convergence: true })
  const answered = page.waitForResponse('**/api/orgs/acme/convergence')
  await withNodes(page, 0)
  await page.goto('/desk')
  await answered
  await expect(page.locator('.inbox-notices')).toHaveCount(0)
})
