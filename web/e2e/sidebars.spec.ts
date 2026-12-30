import { mkdirSync } from 'node:fs'
import { expect, test, type Locator, type Page } from '@playwright/test'
import { resetNode, screenshot, showFirstRequest, trackErrors } from './helpers'

// Every sidebar is the shared one (web/src/shared/sidebar): its edge is dragged to make it wider, it hides to its edge, and both are kept in the browser over a reload. CI keeps a
// screenshot of each, shown, wider and hidden, for a reviewer.

const DIRECTORY = 'e2e-screenshots'

let errors: () => string[]

test.beforeEach(async ({ page, request }) => {
  mkdirSync(DIRECTORY, { recursive: true })
  await resetNode(request, { moreOrgs: false, chart: 'sample' })
  errors = trackErrors(page)
  await page.setViewportSize({ width: 1440, height: 900 })
})

test.afterEach(() => {
  expect(errors()).toEqual([])
})

/** Drags an edge sideways by `by` pixels, from a quarter of the way down it (its middle holds the button that hides the sidebar). */
async function drag(page: Page, edge: Locator, by: number): Promise<void> {
  const box = await edge.boundingBox()
  if (box === null) throw new Error('the edge is not drawn')
  const x = box.x + box.width / 2
  const y = box.y + box.height / 4
  await page.mouse.move(x, y)
  await page.mouse.down()
  await page.mouse.move(x + by / 2, y)
  await page.mouse.move(x + by, y)
  await page.mouse.up()
}

const widthOf = async (target: Locator): Promise<number> => Math.round((await target.boundingBox())?.width ?? 0)

test('the inbox keeps its list width and gives the open request the whole window', async ({ page }) => {
  await page.goto('/desk')
  await showFirstRequest(page)
  const list = page.locator('#desk-list')
  const edge = page.getByRole('separator', { name: 'Width of the list' })
  expect(await widthOf(list)).toBe(296)
  await drag(page, edge, 100)
  expect(await widthOf(list)).toBe(396)
  await screenshot(page, { path: `${DIRECTORY}/sidebar-inbox-wider.png`, animations: 'disabled' })
  await page.reload()
  await showFirstRequest(page)
  expect(await widthOf(page.locator('#desk-list'))).toBe(396)
  await edge.press('Enter')
  await expect(list).toBeHidden()
  await expect.poll(() => widthOf(page.getByRole('article'))).toBe(page.viewportSize()?.width)
  await screenshot(page, { path: `${DIRECTORY}/sidebar-inbox-whole.png`, animations: 'disabled' })
  await page.keyboard.press('Escape')
  await expect(list).toBeVisible()
  expect(await widthOf(list)).toBe(396)
  await expect(page.getByRole('button', { name: 'Hide the list' })).toHaveCount(0)
})

test('the tree of units is made wider by dragging its edge, hides to a strip, and stays as it was left over a reload', async ({ page }) => {
  await page.goto('/org')
  await expect(page.getByRole('group', { name: 'Tree of units' })).toBeVisible()
  const edge = page.getByRole('separator', { name: 'Width of the tree of units' })
  // With nothing open the tree has the page: there is no edge until a page stands beside it.
  await expect(edge).toHaveCount(0)
  await page.getByRole('button', { name: 'App', exact: true }).click()
  await expect(edge).toBeVisible()
  await expect.poll(() => widthOf(page.locator('#units-list'))).toBe(320)
  await drag(page, edge, 80)
  expect(await widthOf(page.locator('#units-list'))).toBe(400)
  await screenshot(page, { path: `${DIRECTORY}/sidebar-units-wider.png`, animations: 'disabled' })
  await page.getByRole('button', { name: 'Hide the tree of units' }).click()
  await expect(page.getByRole('group', { name: 'Tree of units' })).toBeHidden()
  await screenshot(page, { path: `${DIRECTORY}/sidebar-units-hidden.png`, animations: 'disabled' })
  await page.reload()
  await page.getByRole('button', { name: 'Show the tree of units' }).click()
  await expect(page.getByRole('group', { name: 'Tree of units' })).toBeVisible()
  expect(await widthOf(page.locator('#units-list'))).toBe(400)
})
