import { mkdirSync } from 'node:fs'
import { expect, test } from '@playwright/test'
import { pageScrollsSideways, resetNode, stickingOut, trackErrors, screenshot } from './helpers'

// Other home nodes are links. The page reads from its own origin only, never from another home node's.
const OTHERS = JSON.stringify({
  self: 'Personal',
  others: [
    { label: 'Work', origin: 'https://work.example.com' },
    { label: 'A home node with a very long name that must not widen the page', origin: 'https://a-very-long-host-name-for-a-home-node.example.com:8443' },
  ],
})

let errors: () => string[]

test.beforeEach(async ({ page, request }) => {
  await resetNode(request, { usage: true })
  await page.addInitScript((stored) => window.localStorage.setItem('agency.homeNodes', stored), OTHERS)
  errors = trackErrors(page)
})

test.afterEach(() => {
  expect(errors()).toEqual([])
})

for (const width of [375, 430]) {
  test(`the node's name and the list stay inside the page at ${width}px`, async ({ page }) => {
    await page.setViewportSize({ width, height: 800 })
    await page.goto('/settings?item=node')
    await expect(page.locator('.node-chip')).toHaveText('Personal')
    await expect(page.getByRole('list', { name: 'Home nodes' }).getByRole('link', { name: 'Work' })).toBeVisible()
    expect(await pageScrollsSideways(page)).toBe(false)
    expect(await stickingOut(page)).toEqual([])
    const menus = await page.locator('[data-slot="sidebar-menu"]').evaluateAll((all) => all.map((one) => one.scrollWidth <= one.clientWidth))
    expect(menus.every(Boolean)).toBe(true)
  })
}

test('every request of every screen goes to this origin, and a listed node is only opened by a click', async ({ page, baseURL }) => {
  const origin = new URL(baseURL ?? `http://127.0.0.1:${process.env.AGENCY_E2E_PORT ?? '4173'}`).origin
  const others: string[] = []
  page.on('request', (request) => {
    if (new URL(request.url()).origin !== origin) others.push(request.url())
  })
  // The listed node is not there; answer for it so the click can be seen to land.
  await page.route('https://work.example.com/**', (route) => route.fulfill({ status: 200, contentType: 'text/html', body: '<title>work</title>' }))
  for (const path of ['/desk', '/org', '/org/acme/product?tab=budget', '/settings?item=node']) {
    await page.goto(path)
    await page.waitForLoadState('networkidle')
  }
  expect(others).toEqual([])
  await page.getByRole('list', { name: 'Home nodes' }).getByRole('link', { name: 'Work' }).click()
  await expect(page).toHaveURL('https://work.example.com/')
})

test('adds a node from the form, takes it off again, and names the one in use, which the name chip follows', async ({ page }) => {
  await page.goto('/settings?item=node')
  const card = page.getByRole('list', { name: 'Home nodes' })
  await page.getByRole('button', { name: 'Add a home node' }).click()
  await page.getByLabel('Address').fill('lab.example.org')
  await page.getByLabel('Name (optional)').fill('Lab')
  await page.getByRole('button', { name: 'Add', exact: true }).click()
  await expect(card.getByRole('link', { name: 'Lab' })).toHaveAttribute('href', 'https://lab.example.org')
  await card.getByRole('button', { name: 'Take Lab off the list' }).click()
  await expect(card.getByRole('link', { name: 'Lab' })).toHaveCount(0)
  await card.getByRole('button', { name: 'Rename this home node' }).click()
  await card.getByLabel('Name', { exact: true }).fill('Home')
  await card.getByRole('button', { name: 'Save' }).click()
  await expect(page.locator('.node-chip')).toHaveText('Home')
})

// The nodes the node's configuration names, next to the one the owner added by hand; kept as screenshots.
for (const view of [
  { name: 'desktop', width: 1440, height: 900, theme: 'light' },
  { name: 'phone', width: 390, height: 844, theme: 'dark' },
] as const) {
  test(`lists the nodes the node names first, without a way to remove them, in ${view.theme} at ${view.name} width`, async ({ page, request }) => {
    mkdirSync('e2e-screenshots', { recursive: true })
    await resetNode(request, { usage: true, homeNodes: true })
    await page.setViewportSize({ width: view.width, height: view.height })
    await page.goto(`/settings?item=node&theme=${view.theme}`)
    const card = page.getByRole('list', { name: 'Home nodes' })
    await expect(card.getByRole('link', { name: 'Lab (on this machine)' })).toBeVisible()
    // The one in use is no link. The node's two come after it, then the owner's own one (from storage, its label cut at 40 characters as the page keeps it).
    expect(await card.getByRole('listitem').evaluateAll((all) => all.map((one) => one.querySelector('a')?.textContent ?? ''))).toEqual(['', 'Work', 'Lab (on this machine)', 'A home node with a very long name that m'])
    await expect(card.getByText('Node’s configuration', { exact: true })).toHaveCount(2)
    await expect(card.getByRole('button', { name: /^Take Work/ })).toHaveCount(0)
    await expect(card.getByRole('button', { name: /^Take A home node/ })).toHaveCount(1)
    expect(await pageScrollsSideways(page)).toBe(false)
    expect(await stickingOut(page)).toEqual([])
    await screenshot(card, { path: `e2e-screenshots/home-nodes-from-node-${view.theme}-${view.name}.png`, animations: 'disabled' })
  })
}
