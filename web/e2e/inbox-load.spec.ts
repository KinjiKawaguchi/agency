import { expect, test, type Locator, type Page } from '@playwright/test'
import { resetNode } from './helpers'

// The inbox's own files come after the first script. Here they are held back, or refused, to see what stands before them, and that nothing moves when they come.

// The service worker would fetch the files itself, past what holds them here.
test.use({ serviceWorkers: 'block' })

const INBOX_FILES = '**/assets/DeskPage-*.js'
const SIGN_WORDS = '**/assets/signatureRows-*.js'
const READS = ['/api/me', '/api/orgs/acme/teams/app/view', '/api/decisions', '/api/devices']
const VIEWPORTS = [
  { width: 1280, height: 800 },
  { width: 390, height: 844 },
]

const boxOf = async (part: Locator): Promise<{ x: number; y: number; width: number; height: number }> => {
  const box = await part.boundingBox()
  if (box === null) throw new Error(`${part} is not drawn`)
  return box
}

/** Where the frame stands. The search field and the first row are given, as they are a shape first and the real ones after. */
async function frameOf(page: Page, search: Locator, row: Locator): Promise<Record<string, number>> {
  const menu = await boxOf(page.getByRole('navigation', { name: 'Main menu' }))
  const heading = await boxOf(page.getByRole('heading', { level: 1, name: 'Inbox' }))
  const field = await boxOf(search)
  const first = await boxOf(row)
  return {
    menuLeft: menu.x, menuTop: menu.y, menuWidth: menu.width, menuHeight: menu.height,
    headingLeft: heading.x, headingTop: heading.y,
    searchLeft: field.x, searchTop: field.y, searchWidth: field.width, searchHeight: field.height,
    rowLeft: first.x, rowTop: first.y,
  }
}

for (const viewport of VIEWPORTS) {
  test(`stands in its shape while its files are held, and does not move when they come, at ${viewport.width}px`, async ({ page, request }) => {
    await resetNode(request)
    await page.setViewportSize(viewport)
    let letThrough = (): void => undefined
    const held = new Promise<void>((resolve) => (letThrough = resolve))
    await page.route(INBOX_FILES, async (route) => {
      await held
      await route.continue()
    })
    const reads = Promise.all(READS.map((path) => page.waitForResponse((response) => new URL(response.url()).pathname === path)))
    const asked = page.waitForRequest(INBOX_FILES)
    await page.goto('/desk', { waitUntil: 'commit' })
    // The files and the data are asked for together: the data has all come while the files are held.
    await Promise.all([asked, reads])

    await expect(page.locator('.inbox-card-shape').first()).toBeVisible()
    await expect(page.getByRole('option')).toHaveCount(0)
    const filter = page.getByRole('button', { name: 'Filter' })
    await expect(filter).toBeDisabled()
    // This browser is not added as a device, which is said above the inbox: it is waited for, as it takes room.
    await expect(page.locator('.device-notice')).toBeVisible()
    const before = await frameOf(page, page.locator('.inbox-search-shape'), page.locator('.inbox-card-shape').first())

    letThrough()
    const row = page.locator('.inbox').getByRole('option').first()
    await expect(row).toBeVisible()
    await expect(page.locator('.inbox-card-shape')).toHaveCount(0)
    await expect(filter).toBeEnabled()
    const after = await frameOf(page, page.getByRole('searchbox', { name: 'Search requests' }), row)
    const moved = Object.keys(before).filter((edge) => !(Math.abs((after[edge] ?? Number.NaN) - (before[edge] ?? Number.NaN)) <= 1))
    expect(moved.map((edge) => `${edge}: ${before[edge]} to ${after[edge]}`)).toEqual([])
  })
}

test('loads the words of signatures only when needed and keeps requests usable if those words fail', async ({ page, request }) => {
  await resetNode(request)
  let reads = 0
  await page.route(SIGN_WORDS, (route) => {
    reads += 1
    return route.abort()
  })
  await page.goto('/desk')
  const inbox = page.getByRole('region', { name: 'Inbox' })
  await expect(inbox.getByRole('option').first()).toBeVisible()
  expect(reads).toBe(0)

  await resetNode(request, { rootApprovals: true })
  await page.reload()
  const failed = inbox.getByRole('alert').filter({ hasText: 'This part could not be loaded.' })
  await expect(failed).toBeVisible()
  expect(reads).toBeGreaterThan(0)
  await expect(inbox.getByRole('option').first()).toBeEnabled()
  await inbox.getByRole('button', { name: 'Needs a signature' }).click()
  const conditions = inbox.getByRole('group', { name: 'Conditions applied' })
  await expect(conditions).toBeAttached()
  await expect(conditions.getByRole('status')).toHaveCount(0)
  await page.unroute(SIGN_WORDS)
  await failed.getByRole('button').click()
  await expect(inbox.getByRole('option', { name: /iPhone/ })).toBeVisible()
  await expect(conditions.getByRole('status')).toBeVisible()
  await expect(failed).toHaveCount(0)
})

test('says that the page could not be loaded when its files are refused, and loading again brings the request that the address names', async ({ page, request }) => {
  await resetNode(request)
  await page.route(INBOX_FILES, (route) => route.abort())
  await page.goto('/desk?item=acme:app:r-20261124-110000-a1b2')
  const failure = page.getByRole('main').getByRole('alert')
  await expect(failure).toContainText('This page could not be loaded.')
  await expect(page.getByRole('navigation', { name: 'Main menu' })).toBeVisible()

  await page.unroute(INBOX_FILES)
  // The node answers with the build this tab runs, so no new version is spoken of.
  await failure.getByRole('button', { name: 'Load again' }).click()
  await expect(page.getByRole('heading', { level: 2, name: 'Which database should the app use in production?' })).toBeVisible()
})
