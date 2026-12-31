import { mkdirSync } from 'node:fs'
import { expect, test } from '@playwright/test'
import { pageScrollsSideways, resetNode, stickingOut, trackErrors, screenshot } from './helpers'

const DIRECTORY = 'e2e-screenshots'
const VIEWPORTS = [
  { name: 'desktop', width: 1280, height: 900 },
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

for (const theme of ['light', 'dark'] as const) {
  for (const viewport of VIEWPORTS) {
    test(`shows the owner an org’s members, seats and what waits for the root key, in ${theme} at ${viewport.name} width`, async ({ page, request }) => {
      await resetNode(request, { members: true })
      await page.setViewportSize({ width: viewport.width, height: viewport.height })
      await page.goto(`/org?page=members&theme=${theme}`)
      await expect(page.getByRole('article').getByRole('heading', { level: 2, name: 'Members' }).first()).toBeVisible()
      await page.getByRole('button', { name: /^Carol/ }).click()
      await expect(page.getByRole('list', { name: 'Browsers and apps that sign' })).toBeVisible()
      await expect(page.getByText('Remove Carol’s “Laptop”')).toBeVisible()
      expect(await pageScrollsSideways(page)).toBe(false)
      expect(await stickingOut(page)).toEqual([])
      await screenshot(page, { path: `${DIRECTORY}/members-${theme}-${viewport.name}.png`, fullPage: true, animations: 'disabled' })
    })
  }
}

test('keeps the sentence of a waiting change beside its mark on a phone, however long the name of the device is', async ({ page, request }) => {
  await resetNode(request, { members: true })
  await page.setViewportSize({ width: 390, height: 844 })
  await page.route('**/api/orgs/acme/members', async (route) => {
    const answer = await (await route.fetch()).json()
    const added = { id: 'h1', org: 'acme', kind: 'addDevice', member: 'carol', label: 'The tablet that stands in the kitchen at home', what: 'add', receivedAt: new Date().toISOString() }
    await route.fulfill({ json: { ...answer, held: [added] } })
  })
  await page.goto('/org?page=members&lang=en')
  const line = page.locator('.mb-held > li')
  await expect(line).toContainText('The tablet that stands in the kitchen at home')
  const [mark, sentence] = await Promise.all([line.locator('.kind-mark').boundingBox(), line.locator('.mb-change').boundingBox()])
  if (mark === null || sentence === null) throw new Error('the line is not drawn')
  expect(sentence.x).toBeGreaterThanOrEqual(mark.x + mark.width)
  expect(sentence.y).toBeLessThan(mark.y + mark.height)
})

test('has no row in the menu, and opens the chart, on a node that does not report members', async ({ page, request }) => {
  await resetNode(request, {})
  await page.goto('/org?page=members')
  await expect(page.getByRole('link', { name: 'Org chart' })).toHaveAttribute('aria-current', 'page')
  await expect(page.getByRole('link', { name: 'Members' })).toHaveCount(0)
})

for (const viewport of VIEWPORTS) {
  test(`keeps Members named and selected while its access is being read at ${viewport.name} width`, async ({ page, request }) => {
    await resetNode(request, { members: true })
    await page.setViewportSize(viewport)
    let release = (): void => undefined
    const held = new Promise<void>((resolve) => { release = resolve })
    await page.route('**/api/orgs/acme/members', async (route) => { await held; await route.continue() })
    const asked = page.waitForRequest('**/api/orgs/acme/members')
    try {
      await page.goto('/org?page=members&lang=en')
      await asked
      const heading = page.getByRole('heading', { name: 'Members', exact: true })
      await expect(heading).toBeVisible()
      if (viewport.name === 'phone') await heading.getByRole('button', { name: 'Members' }).click()
      await expect(page.getByRole('link', { name: 'Members', exact: true })).toHaveAttribute('aria-current', 'page')
    } finally {
      release()
    }
  })
}

test('shows and searches a department from a node that lists members without units', async ({ page, request }) => {
  await resetNode(request, { members: true })
  await page.route('**/api/orgs/acme/members', (route) => route.fulfill({ json: {
    org: 'acme',
    members: [{ id: 'auditor', label: 'Stock auditor', role: 'member', isHosted: false, department: 'inventory', devices: [] }],
    seats: [], externals: [],
  } }))
  await page.goto('/org?page=members&lang=en')
  const row = page.getByRole('button', { name: /Stock auditor/ })
  await expect(page.getByText('Department inventory', { exact: true })).toBeVisible()
  const filter = page.getByRole('searchbox')
  await filter.fill('not a department')
  await expect(row).toHaveCount(0)
  await filter.fill('inventory')
  await expect(row).toBeVisible()
})

test('prefers a named chart path and shows and searches departments when the chart lacks one', async ({ page, request }) => {
  await resetNode(request, { members: true, chart: 'sample' })
  const details = { role: 'member', isHosted: false, devices: [] }
  await page.route('**/api/orgs/acme/members', (route) => route.fulfill({ json: {
    org: 'acme',
    members: [
      { ...details, id: 'auditor', label: 'Stock auditor', department: 'inventory' },
      { ...details, id: 'planner', label: 'Space planner', unit: 'gone', department: 'facilities' },
      { ...details, id: 'developer', label: 'Web developer', department: 'dev' },
    ],
    seats: [], externals: [],
  } }))
  await page.goto('/org?page=members&lang=en')
  const row = (name: string) => page.getByRole('list', { name: 'People' }).getByRole('listitem').filter({
    has: page.getByRole('button', { name, exact: true }),
  })
  const named = row('Web developer')
  const auditor = row('Stock auditor')
  const planner = row('Space planner')
  await expect(named.getByTitle('Product › Development')).toBeVisible()
  await expect(named.getByText('Department dev', { exact: true })).toHaveCount(0)
  await expect(auditor.getByText('Department inventory', { exact: true })).toBeVisible()
  await expect(planner.getByText('Department facilities', { exact: true })).toBeVisible()

  const filter = page.getByRole('searchbox')
  await filter.fill('inventory')
  await expect(auditor).toBeVisible()
  await expect(named).toHaveCount(0)
  await expect(planner).toHaveCount(0)
  await filter.fill('facilities')
  await expect(planner).toBeVisible()
  await expect(auditor).toHaveCount(0)
  await filter.fill('Product')
  await expect(named).toBeVisible()
  await expect(planner).toHaveCount(0)
})

test('keeps a space over and under the search while the list goes by under it', async ({ page, request }) => {
  await resetNode(request, { members: true })
  await page.setViewportSize({ width: 390, height: 500 })
  await page.goto('/org?page=members&lang=en')
  const search = page.getByRole('searchbox')
  await expect(search).toBeVisible()
  const spaces = await search.evaluate((field) => {
    const box = field.closest('.find-box') as HTMLElement
    box.scrollIntoView({ block: 'start' })
    const [inner, outer] = [field.getBoundingClientRect(), box.getBoundingClientRect()]
    const icon = (box.querySelector('.icon') as Element).getBoundingClientRect()
    return { over: inner.top - outer.top, under: outer.bottom - inner.bottom, offCentre: Math.abs(icon.top + icon.height / 2 - (inner.top + inner.height / 2)) }
  })
  expect(spaces.over).toBe(12)
  expect(spaces.under).toBe(8)
  expect(spaces.offCentre).toBeLessThan(1)
})

test('sets what went wrong with an invitation in bold, and the line beside its mark not', async ({ page, request }) => {
  await resetNode(request, { members: true, claims: 'waiting' })
  // A place that somebody waits for offers no invitation.
  await page.route('**/api/claims', (route) => route.fulfill({ json: { claims: [] } }))
  await page.goto('/org?page=members&lang=en')
  await page.getByRole('button', { name: /^Invite / }).first().click()
  const form = page.locator('form.mb-invite')
  await form.getByRole('textbox').fill('not an address')
  await form.getByRole('button').click()
  const weightOf = (selector: string) => page.locator(selector).first().evaluate((one) => Number(getComputedStyle(one).fontWeight))
  await expect(form.getByRole('alert')).toBeVisible()
  expect(await weightOf('.invite-wrong')).toBeGreaterThanOrEqual(600)
  expect(await weightOf('.mb-waits [data-slot="info"]')).toBe(400)
})
