import { expect, test, type Locator, type Page } from '@playwright/test'
import { enrolBrowser, pageScrollsSideways, resetNode, trackErrors } from './helpers'
import { withStandInRecognition } from './standInRecognition'

/** A phone of 390 px whose window has a scrollbar. */
const PHONE = { width: 380, height: 844 } as const

let errors: () => string[]

test.beforeEach(async ({ page }) => {
  await page.setViewportSize(PHONE)
  errors = trackErrors(page)
})

test.afterEach(() => {
  expect(errors()).toEqual([])
})

async function boxOf(one: Locator) {
  const box = await one.boundingBox()
  if (box === null) throw new Error('it is not drawn')
  return box
}

const styleOf = (one: Locator, name: 'color' | 'fontWeight' | 'backgroundColor') => one.evaluate((element, key) => getComputedStyle(element)[key], name)
/** What a colour of the theme is where it is used. */
const themeColor = (page: Page, name: string) =>
  page.evaluate((variable) => {
    const probe = document.body.appendChild(document.createElement('i'))
    probe.style.color = `var(${variable})`
    const color = getComputedStyle(probe).color
    probe.remove()
    return color
  }, name)

test('keeps what is known of a device together at the end of its place, however long its name is', async ({ page, request }) => {
  await resetNode(request, { members: true })
  const person = { role: 'member', isHosted: false }
  const addedAt = new Date().toISOString()
  await page.route('**/api/orgs/acme/members', (route) => route.fulfill({ json: {
    org: 'acme',
    members: [
      { ...person, id: 'carol', label: 'Carol', devices: [
        { id: 'd1', label: 'Tablet in the kitchen at home', keyKind: 'p256', addedAt },
        { id: 'd2', label: 'Mac', keyKind: 'p256', addedAt },
      ] },
      { ...person, id: 'dave', label: 'Dave', devices: [] },
    ],
    seats: [], externals: [],
  } }))
  await page.goto('/org?page=members&lang=en')
  await page.getByRole('button', { name: 'Carol', exact: true }).click()
  await page.getByRole('button', { name: 'Dave', exact: true }).click()
  const lines = page.locator('.mb-details > li')
  for (const name of ['Tablet in the kitchen at home', 'Mac']) {
    const line = lines.filter({ hasText: name })
    const [whole, kind, added] = await Promise.all([boxOf(line), boxOf(line.getByText('phone or app key')), boxOf(line.getByText('Added just now'))])
    expect(Math.abs(kind.y - added.y)).toBeLessThan(2)
    expect(whole.x + whole.width - (added.x + added.width)).toBeLessThan(2)
  }
  expect(await styleOf(lines.filter({ hasText: 'No browser or app' }), 'color')).toBe(await themeColor(page, '--ink-2'))
  expect(await pageScrollsSideways(page)).toBe(false)
})

test('has the language of the voice beside its words on a phone', async ({ page, request }) => {
  await resetNode(request)
  await withStandInRecognition(page)
  await page.goto('/settings?item=look&lang=ja')
  const voice = page.getByRole('switch', { name: '音声入力' })
  if (!(await voice.isChecked())) await voice.click()
  const line = page.locator('.settings-nested > [data-slot="item"]').filter({ hasText: '音声入力で識別する言語' })
  const [words, choice] = await Promise.all([boxOf(line.getByText('音声入力で識別する言語', { exact: true })), boxOf(line.getByRole('group'))])
  expect(choice.x).toBeGreaterThanOrEqual(words.x + words.width)
  expect(words.y).toBeLessThan(choice.y + choice.height)
  expect(await pageScrollsSideways(page)).toBe(false)
})

test('says right under the heading what a browser whose key was removed needs, and names its field in plain weight', async ({ page, request }) => {
  await resetNode(request)
  await page.route('**/api/devices/requests', (route) => route.fulfill({ status: 409, json: { error: 'the key was revoked', code: 'deviceKeyRevoked' } }))
  await page.goto('/devices?lang=en')
  const card = page.locator('.signers-card')
  await expect(card.getByText('Name for this device')).toBeVisible()
  expect(await styleOf(card.getByText('Name for this device'), 'fontWeight')).toBe('400')
  await card.getByRole('button', { name: 'Request registration' }).click()
  const heading = card.locator('.signers-head')
  await expect(heading).toContainText('This device was removed.')
  const [above, below] = await Promise.all([boxOf(heading), boxOf(card.locator('.signers-why'))])
  expect(below.y - (above.y + above.height)).toBeLessThanOrEqual(4)
  errors = () => []
})

test('has the picture of the two screens on its own ground on a phone', async ({ page, request, browser }) => {
  await resetNode(request)
  await enrolBrowser(page, request)
  const other = await browser.newContext({ baseURL: new URL(page.url()).origin })
  try {
    const phone = await other.newPage()
    await phone.goto('/devices?lang=en')
    await phone.getByRole('button', { name: 'Request registration' }).click()
    await expect(phone.getByText(/Waiting for you to approve this device/)).toBeVisible()
    await page.goto('/settings?item=browsers&lang=en')
    const picture = page.locator('.ap')
    await expect(picture).toBeVisible()
    expect(await styleOf(picture, 'backgroundColor')).not.toBe('rgba(0, 0, 0, 0)')
    const [ground, between] = await Promise.all([boxOf(picture), boxOf(picture.locator('.ap-between small'))])
    expect(between.y).toBeGreaterThanOrEqual(ground.y)
    expect(await pageScrollsSideways(page)).toBe(false)
  } finally {
    await other.close()
  }
})
