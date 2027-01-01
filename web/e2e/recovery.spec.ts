import { mkdirSync } from 'node:fs'
import { expect, test, type Page } from '@playwright/test'
import { HAIR, pageScrollsSideways, resetNode, trackErrors, screenshot } from './helpers'

const DIRECTORY = 'e2e-screenshots'
const VIEWPORTS = [
  { name: 'desktop', width: 1280, height: 900 },
  { name: 'phone', width: 390, height: 844 },
] as const

let errors: () => string[]

test.beforeEach(async ({ page, request }) => {
  mkdirSync(DIRECTORY, { recursive: true })
  await resetNode(request, { recovery: true })
  errors = trackErrors(page)
})

test.afterEach(() => {
  expect(errors()).toEqual([])
})

for (const theme of ['light', 'dark'] as const) {
  for (const viewport of VIEWPORTS) {
    test(`a recovery that waits is at the top of the desk, in ${theme} at ${viewport.name} width`, async ({ page }) => {
      await page.setViewportSize({ width: viewport.width, height: viewport.height })
      await page.goto(`/desk?theme=${theme}`)
      const notice = page.getByRole('alert', { name: 'Recovery of an org' })
      await expect(page.locator('.desk-pile .recovery-notice')).toBeVisible()
      await expect(page.locator('.inbox-search input')).toBeVisible()
      const top = async (selector: string) => page.locator(selector).evaluate((el) => el.getBoundingClientRect().top)
      expect(await top('.inbox-head')).toBeLessThan(await top('.recovery-notice'))
      expect(await top('.recovery-notice')).toBeLessThan(await top('.inbox-search'))
      await expect(notice).toBeVisible()
      await expect(notice).toContainText('A recovery of Acme was started.')
      await expect(notice.getByText(/^The recovery can be finished from .+\.$/)).toBeVisible()
      await expect(notice).toContainText('agency root-cancel-recovery --org acme')
      await expect(notice.getByRole('button')).toHaveCount(0)
      expect(await pageScrollsSideways(page)).toBe(false)
      await screenshot(page, { path: `${DIRECTORY}/recovery-${theme}-${viewport.name}.png`, animations: 'disabled' })
    })
  }
}

/** The node says a recovery of this many orgs waits. This node holds the root key of every other one. */
async function withRecoveries(page: Page, count: number): Promise<void> {
  await page.route('**/api/me', async (route) => {
    const response = await route.fetch()
    const me = (await response.json()) as { orgs: object[] }
    const more = Array.from({ length: count - 1 }, (_, n) => ({ ...me.orgs[0], id: `org-${n + 1}`, label: `A subsidiary with a rather long name ${n + 1}`, teams: [], isRoot: n % 2 === 1, recovery: { takesEffectAt: '2027-01-20T00:00:00Z', newRootKey: `ed25519:${'A'.repeat(43)}`, replacesRecoveryKey: true } }))
    await route.fulfill({ response, json: { ...me, orgs: [...me.orgs, ...more] } })
  })
}

for (const viewport of VIEWPORTS) {
  test(`forty recoveries take the room of three at ${viewport.name} width, and each row unfolds to the command`, async ({ page }) => {
    await page.setViewportSize({ width: viewport.width, height: viewport.height })
    const notice = page.locator('.recovery-notice')
    const height = () => notice.evaluate((one) => one.getBoundingClientRect().height)
    await withRecoveries(page, 3)
    await page.goto('/desk')
    await expect(notice.getByRole('alert')).toContainText('Recoveries of 3 orgs were started.')
    const ofThree = await height()
    // That a third one follows is seen, and not only counted: the upper part of its name stands over the edge of the list.
    const third = await notice.locator('.recovery-list').evaluate((list) => {
      const name = list.querySelector('li:nth-child(3) .notice-thing > span')!.getBoundingClientRect()
      return (list.getBoundingClientRect().bottom - name.top) / name.height
    })
    expect(third).toBeGreaterThan(0.55)
    expect(third).toBeLessThan(0.8)
    await page.unroute('**/api/me')
    await withRecoveries(page, 40)
    await page.reload()
    await expect(notice.getByRole('alert')).toContainText('Recoveries of 40 orgs were started.')
    expect(await height()).toBeCloseTo(ofThree, 1)
    await expect(notice.getByText(/^The first can be finished from .+\.$/)).toBeVisible()
    // The sentences may take a second line, with the time and the font of the machine; the rows take the same room, and around both there is only the padding.
    const [said, rows] = await notice.evaluate((one) => ['.recovery-body', '.recovery-list'].map((part) => one.querySelector(part)!.getBoundingClientRect().height))
    expect(rows).toBeLessThanOrEqual(104 + HAIR)
    expect(ofThree - said! - rows!).toBeLessThanOrEqual(32 + HAIR)

    const acme = notice.getByRole('button', { name: 'Acme How to cancel it' })
    await acme.click()
    const command = notice.getByText('agency root-cancel-recovery --org acme')
    await expect(command).toBeInViewport({ ratio: 1 })
    await expect(notice.getByText('A recovery of Acme was started.')).toBeVisible()
    expect(await notice.locator('.recovery-list').evaluate((one) => one.getBoundingClientRect().height)).toBeLessThanOrEqual(320 + HAIR)
    expect(await notice.evaluate((one) => one.scrollWidth - one.clientWidth)).toBeLessThanOrEqual(0)
    expect(await pageScrollsSideways(page)).toBe(false)
  })
}

test('the last of forty recoveries is reached and unfolded by the keys alone', async ({ page }) => {
  await withRecoveries(page, 40)
  await page.goto('/desk')
  const rows = page.locator('.recovery-notice').getByRole('button')
  await rows.first().focus()
  for (let n = 1; n < 40; n += 1) await page.keyboard.press('Tab')
  await expect(rows.last()).toBeFocused()
  await expect(rows.last()).toBeInViewport({ ratio: 1 })
  await page.keyboard.press('Enter')
  await expect(rows.last()).toHaveAttribute('aria-expanded', 'true')
  await expect(page.locator('.recovery-notice').getByText('Its owner can cancel it.').last()).toBeVisible()
})
