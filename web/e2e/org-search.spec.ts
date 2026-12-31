import { mkdirSync } from 'node:fs'
import { expect, test, type Page } from '@playwright/test'
import sample from '../../testdata/orgchart.sample.json' with { type: 'json' }
import { pageScrollsSideways, resetNode, screenshot, trackErrors } from './helpers'

// The search over the org's tree, on an org with more units and people than a screen shows. CI keeps a screenshot of the narrowed tree, of a match opened from it, and of none found.

const DIRECTORY = 'e2e-screenshots'
const alice = sample.members[0]
const rows = Array.from({ length: 40 }, (_, index) => index)
const big = {
  ...sample,
  units: [...sample.units, ...rows.map((index) => ({ id: `cell-${index}`, label: `Cell ${index}`, parent: 'web', holds: { people: 1, agents: 0 } }))],
  members: [...sample.members, ...rows.map((index) => ({ ...alice, id: `alice-${index}`, label: `Alice ${index}`, heads: [], unit: `cell-${index}` })), { ...alice, id: 'hanako', label: '花子', heads: [], unit: 'cell-39' }],
}

async function openOrg(page: Page, path: string): Promise<void> {
  await page.route('**/api/orgs/acme/chart', (route) => route.fulfill({ json: big }))
  await page.goto(path)
  await expect(page.locator('.unit-tree')).toBeVisible()
}

const CASES = [
  { locale: 'en', theme: 'light', field: 'Search units and participants', none: 'Nothing found', viewport: { name: 'wide', width: 1440, height: 1000 } },
  { locale: 'ja', theme: 'dark', field: '名前、チーム', none: '見つかりませんでした', viewport: { name: 'phone', width: 390, height: 844 } },
] as const

for (const one of CASES) {
  test(`finds a member and opens their page from the search of the tree, ${one.locale} at ${one.viewport.name} width in ${one.theme}`, async ({ page, request }) => {
    mkdirSync(DIRECTORY, { recursive: true })
    await resetNode(request, { chart: 'sample' })
    const errors = trackErrors(page)
    await page.setViewportSize(one.viewport)
    await openOrg(page, `/org/acme?lang=${one.locale}&theme=${one.theme}`)
    const field = page.getByRole('searchbox', { name: one.field })
    const people = page.locator('[data-person]')

    await field.fill('alice')
    // The first page of the cells under Web, each with its one person, and the two found above them.
    await expect(page.locator('[data-more]')).toBeVisible()
    expect(await people.count()).toBeGreaterThanOrEqual(20)
    expect(await pageScrollsSideways(page)).toBe(false)
    await screenshot(page, { path: `${DIRECTORY}/org-search-hits-${one.viewport.name}.png` })
    await field.fill('zzz')
    await expect(page.getByText(one.none)).toBeVisible()
    await expect(people).toHaveCount(0)
    await screenshot(page, { path: `${DIRECTORY}/org-search-none-${one.viewport.name}.png` })

    await field.fill('alice cell 39')
    await expect(people).toHaveCount(1)
    const row = page.locator('[data-person="alice-39"] .unit-person-name')
    await row.click()
    await expect(page).toHaveURL(/\/org\/acme\/cell-39\?.*person=alice-39/)
    await expect(page.getByRole('heading', { level: 2, name: 'Alice 39' })).toBeVisible()
    if (one.viewport.name === 'wide') {
      await expect(row).toBeFocused()
      await expect(row).toBeInViewport()
    }
    await screenshot(page, { path: `${DIRECTORY}/org-search-opened-${one.viewport.name}.png` })
    expect(errors()).toEqual([])
  })
}

test('comes back to the tree where it was scrolled once the words are cleared, and finds a name while an input method composes it', async ({ page, request }) => {
  await resetNode(request, { chart: 'sample' })
  await page.setViewportSize({ width: 1440, height: 700 })
  await openOrg(page, '/org/acme?lang=ja')
  const field = page.getByRole('searchbox', { name: '名前、チーム' })
  const tree = page.locator('.unit-tree')
  await tree.evaluate((node) => node.scrollTo({ top: 300 }))
  await field.focus()
  const session = await page.context().newCDPSession(page)
  await session.send('Input.imeSetComposition', { text: '花子', selectionStart: 2, selectionEnd: 2 })
  await expect(page.locator('[data-person]')).toHaveCount(1)
  await session.send('Input.insertText', { text: '花子' })
  await expect(field).toHaveValue('花子')
  await expect(page.locator('[data-person]')).toHaveCount(1)
  await field.fill('')
  await expect(tree).toBeVisible()
  await expect.poll(() => tree.evaluate((node) => node.scrollTop)).toBe(300)
})

test('centers the chart and folds the organization in place from the keyboard', async ({ page, request }) => {
  await resetNode(request, { chart: 'sample' })
  await page.setViewportSize({ width: 1440, height: 900 })
  await openOrg(page, '/org/acme?lang=en')
  const heading = page.getByRole('heading', { name: 'Org chart', exact: true })
  await expect(heading).toBeVisible()
  await expect(heading.locator('.icon')).toBeVisible()
  const root = page.getByRole('button', { name: 'Fold Acme', exact: true })
  const list = page.locator('.units-list')
  const search = page.getByRole('searchbox')
  const rect = (node: HTMLElement | SVGElement) => node.getBoundingClientRect().toJSON() as { x: number; width: number }
  const frame = await list.evaluate(rect)
  const field = await search.evaluate(rect)
  expect(field.width).toBe(744)
  expect(field.x - frame.x).toBeCloseTo((frame.width - 744) / 2)
  expect((await root.evaluate(rect)).x).toBe(field.x)
  const address = page.url()
  await root.press('Enter')
  const folded = page.getByRole('button', { name: 'Open Acme', exact: true })
  await expect(folded).toHaveAttribute('aria-expanded', 'false')
  await expect(page.locator('.org-branch')).toHaveCSS('height', '0px')
  await folded.press('Space')
  await expect(root).toHaveAttribute('aria-expanded', 'true')
  await expect(page).toHaveURL(address)
  expect(await pageScrollsSideways(page)).toBe(false)
})

test('aligns the phone chart inside the usable edges and keeps the page switch', async ({ page, request }) => {
  await resetNode(request, { chart: 'sample' })
  await page.setViewportSize({ width: 390, height: 844 })
  await openOrg(page, '/org/acme?lang=ja')
  const name = page.locator('.org-head').getByRole('button', { name: /組織図/ })
  await expect(name).toHaveAttribute('aria-haspopup', 'dialog')
  const width = await page.evaluate(() => document.documentElement.getBoundingClientRect().width)
  const tree = page.locator('.unit-tree')
  for (const row of [page.getByRole('searchbox'), tree]) {
    await expect(row).toBeVisible()
    const box = await row.evaluate((node) => node.getBoundingClientRect().toJSON() as { left: number; right: number })
    expect(box.left).toBe(4)
    expect(box.right).toBe(width - 4)
  }
  // The tree reserves a second gutter for its own scrollbar.
  const content = await tree.evaluate((node) => node.clientWidth)
  const root = page.getByRole('button', { name: 'Acmeをたたむ' })
  await expect(root).toBeVisible()
  const box = await page.locator('.org-row').evaluate((node) => node.getBoundingClientRect().toJSON() as { left: number; width: number })
  expect(box.left).toBe(4)
  expect(box.width).toBe(content)
  expect(await pageScrollsSideways(page)).toBe(false)
})
