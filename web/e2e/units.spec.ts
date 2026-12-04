import { expect, test, type Page } from '@playwright/test'
import { pageScrollsSideways, resetNode } from './helpers'

// The org screen's tree of units: the layout that jsdom cannot see. A branch 14 levels deep, then the shallower rows after it, and enough rows after those to scroll the deep branch up under the stack.

const unit = (id: string, parent?: string) => ({ id, label: `Unit ${id}`, ...(parent === undefined ? {} : { parent }), holds: { people: 0, agents: 0 } })
const DEEP = {
  org: 'acme',
  label: 'Acme',
  version: 1,
  shape: 2,
  units: [unit('u0'), ...Array.from({ length: 13 }, (_, index) => unit(`u${index + 1}`, `u${index}`)), unit('b', 'u0'), unit('c'), ...Array.from({ length: 12 }, (_, index) => unit(`z${index}`))],
  members: [],
}

async function openDeepTree(page: Page, request: Parameters<typeof resetNode>[0]): Promise<void> {
  await resetNode(request, { chart: 'sample' })
  await page.route(/\/api\/orgs\/[^/]+\/chart$/, (route) => route.fulfill({ json: DEEP }))
  await page.setViewportSize({ width: 390, height: 800 })
  await page.goto('/org')
  await expect(page.getByRole('group', { name: 'Tree of units' })).toBeVisible()
}

/** Scrolls so that the row of `id` is `below` pixels under the top of the frame: clear of the stack, which is at most a hundred pixels. */
const scrollToRow = (page: Page, id: string, below = 0) =>
  page.locator('.unit-tree').evaluate(
    (tree, [unitId, offset]) => {
      const row = tree.querySelector<HTMLElement>(`[data-unit="${unitId}"]`) as HTMLElement
      tree.scrollTop += row.getBoundingClientRect().top - tree.getBoundingClientRect().top - Number(offset)
    },
    [id, below] as const,
  )

/** Waits for the slide of the tree to end: a box measured during it is not where it will stay. */
const settled = (page: Page) => page.locator('.unit-canvas').evaluate((canvas) => Promise.all(canvas.getAnimations().map((animation) => animation.finished)))

const shiftOf = (page: Page) => page.locator('.unit-canvas').evaluate((canvas) => Number.parseFloat(canvas.style.getPropertyValue('--shift')))

test('a row shallower than the one being read stays on screen, at the left edge', async ({ page, request }) => {
  await openDeepTree(page, request)
  await scrollToRow(page, 'u13', 100)
  await expect.poll(() => shiftOf(page)).toBeGreaterThanOrEqual(160)
  await settled(page)
  const frame = (await page.locator('.unit-tree').boundingBox())!
  for (const id of ['b', 'c']) {
    const button = (await page.locator(`[data-unit="${id}"] .unit-node`).boundingBox())!
    expect(button.x).toBeGreaterThanOrEqual(frame.x - 1)
    expect(button.x + button.width).toBeLessThanOrEqual(frame.x + frame.width + 1)
  }
  expect(await pageScrollsSideways(page)).toBe(false)
})

test('a unit chosen from the stack on top comes to rest below the stack, not behind it', async ({ page, request }) => {
  await openDeepTree(page, request)
  await scrollToRow(page, 'u13', 100)
  const more = page.getByRole('button', { name: /more levels up/ })
  // "… 9 more levels up" goes to the nearest of the nine, the tenth unit of the way down: u8.
  const hidden = Number.parseInt((await more.textContent())!.replace(/\D+/g, ' ').trim(), 10)
  await more.click()
  await expect(async () => {
    await settled(page)
    const stack = (await page.locator('.unit-stack').boundingBox())!
    const target = (await page.locator(`[data-unit="u${hidden - 1}"] .unit-node`).boundingBox())!
    expect(target.y).toBeGreaterThanOrEqual(stack.y + stack.height - 1)
  }).toPass()
})

for (const [name, width] of [['wide', 1280], ['narrow', 390]] as const) {
  test(`a row of a person or agent in the tree carries no role or affiliation tag, ${name}`, async ({ page, request }) => {
    await resetNode(request, { chart: 'sample' })
    await page.setViewportSize({ width, height: 900 })
    await page.goto('/org')
    await expect(page.getByRole('group', { name: 'Tree of units' })).toBeVisible()
    await expect(page.locator('[data-person]').first()).toBeVisible()
    expect(await page.locator('[data-person]').count()).toBeGreaterThan(3)
    await expect(page.locator('.unit-tag')).toHaveCount(0)
    await expect(page.locator('[data-person]').filter({ hasText: /Head|Also here/ })).toHaveCount(0)
  })
}
