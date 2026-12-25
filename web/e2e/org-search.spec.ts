import { mkdirSync } from 'node:fs'
import { expect, test, type Page } from '@playwright/test'
import sample from '../../testdata/orgchart.sample.json' with { type: 'json' }
import { pageScrollsSideways, resetNode, screenshot, trackErrors } from './helpers'

// The search over the org's tree, on an org with more units and people than a screen shows. CI keeps a screenshot of the matches, of a match opened in the tree, and of none found.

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
  { locale: 'en', theme: 'light', field: 'Search units and participants', none: /Nothing found/, viewport: { name: 'wide', width: 1440, height: 1000 } },
  { locale: 'ja', theme: 'dark', field: '単位やメンバーを検索', none: /見つかりません/, viewport: { name: 'phone', width: 390, height: 844 } },
] as const

for (const one of CASES) {
  test(`finds a member and opens their page from the search of the tree, ${one.locale} at ${one.viewport.name} width in ${one.theme}`, async ({ page, request }) => {
    mkdirSync(DIRECTORY, { recursive: true })
    await resetNode(request, { chart: 'sample' })
    const errors = trackErrors(page)
    await page.setViewportSize(one.viewport)
    await openOrg(page, `/org/acme?lang=${one.locale}&theme=${one.theme}`)
    const field = page.getByRole('searchbox', { name: one.field })
    const hits = page.locator('.unit-hit')

    await field.fill('alice')
    await expect(hits).toHaveCount(30)
    await expect(page.locator('.unit-tree')).toBeHidden()
    expect(await pageScrollsSideways(page)).toBe(false)
    await screenshot(page, { path: `${DIRECTORY}/org-search-hits-${one.viewport.name}.png` })
    await field.fill('zzz')
    await expect(page.getByText(one.none)).toBeVisible()
    await screenshot(page, { path: `${DIRECTORY}/org-search-none-${one.viewport.name}.png` })

    await field.fill('alice cell 39')
    await expect(hits).toHaveCount(1)
    await hits.click()
    await expect(page).toHaveURL(/\/org\/acme\/cell-39\?.*person=alice-39/)
    await expect(page.getByRole('heading', { level: 2, name: 'Alice 39' })).toBeVisible()
    if (one.viewport.name === 'wide') {
      const row = page.locator('[data-person="alice-39"] .unit-person-name')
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
  const field = page.getByRole('searchbox', { name: '単位やメンバーを検索' })
  const tree = page.locator('.unit-tree')
  await tree.evaluate((node) => node.scrollTo({ top: 300 }))
  await field.focus()
  const session = await page.context().newCDPSession(page)
  await session.send('Input.imeSetComposition', { text: '花子', selectionStart: 2, selectionEnd: 2 })
  await expect(page.locator('.unit-hit')).toHaveCount(1)
  await session.send('Input.insertText', { text: '花子' })
  await expect(field).toHaveValue('花子')
  await expect(page.locator('.unit-hit')).toHaveCount(1)
  await field.fill('')
  await expect(tree).toBeVisible()
  expect(await tree.evaluate((node) => node.scrollTop)).toBe(300)
})
