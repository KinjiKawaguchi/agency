import { expect, test, type Page } from '@playwright/test'
import { HAIR, pageScrollsSideways, resetNode, stickingOut } from './helpers'

// The changes of a team's targets that wait for the root key's signature stand in one line over its goals, whatever their number.

// The service worker would answer the reads itself, past what changes them here.
test.use({ serviceWorkers: 'block' })

const LINE = /^\d+ changes of targets wait for the root key's signature$/

async function withHeld(page: Page, count: number): Promise<void> {
  const change = (n: number) => ({ id: `h${n}`, org: 'acme', kind: 'setTarget', member: 'alice', unit: 'app', kpi: n === 1 ? 'activation' : `kpi-${n}`, value: '45', by: '2027-02-01', what: 'set a target', receivedAt: '2027-01-01T00:00:00Z' })
  await page.route('**/api/me', async (route) => {
    const response = await route.fetch()
    await route.fulfill({ response, json: { ...(await response.json()), rootChanges: Array.from({ length: count }, (_, index) => change(index + 1)) } })
  })
  await page.route('**/api/about', async (route) => {
    const response = await route.fetch()
    const about = (await response.json()) as { capabilities: string[] }
    await route.fulfill({ response, json: { ...about, capabilities: [...about.capabilities, 'targetChanges'] } })
  })
}

for (const { width, height } of [{ width: 390, height: 844 }, { width: 1280, height: 900 }]) {
  test(`takes one line for three as for forty, and its list scrolls in itself, at ${width}px`, async ({ page, request }) => {
    await resetNode(request, { chart: 'sample', outcomes: true })
    await page.setViewportSize({ width, height })
    const heights: number[] = []
    for (const count of [3, 40]) {
      await page.unrouteAll({ behavior: 'ignoreErrors' })
      await withHeld(page, count)
      await page.goto('/org/acme/app?tab=goal')
      await expect(page.locator('.unit-goal-waiting')).toContainText(`${count} changes of targets`)
      heights.push((await page.locator('.unit-goal-waiting').boundingBox())!.height)
      expect(await pageScrollsSideways(page)).toBe(false)
      expect(await stickingOut(page)).toEqual([])
    }
    expect(heights[1]).toBeCloseTo(heights[0]!, 1)
    await page.getByRole('button', { name: LINE }).click()
    const card = page.getByRole('dialog', { name: LINE })
    await expect.poll(async () => (await card.boundingBox())!.height).toBeLessThanOrEqual(Math.min(320, height / 2) + HAIR)
    const last = card.getByRole('button', { name: /^kpi-40/ })
    await expect(last).not.toBeInViewport()
    await expect(card.getByText('It is listed in the inbox.')).toBeInViewport({ ratio: 1 })
    await card.hover()
    await page.mouse.wheel(0, 5000)
    await expect(last).toBeInViewport({ ratio: 1 })
  })
}

test('tells by the keys alone what each asks, and describes the Edit of a goal by its own change', async ({ page, request }) => {
  await resetNode(request, { chart: 'sample', outcomes: true })
  await withHeld(page, 3)
  await page.route('**/api/orgs/acme/chart', async (route) => {
    const response = await route.fetch()
    const chart = (await response.json()) as { units: { id: string }[] }
    const units = chart.units.map((unit) => (unit.id === 'app' ? { ...unit, targets: [{ kpi: 'activation', value: '40', by: '2027-01-31' }] } : unit))
    await route.fulfill({ response, json: { ...chart, units, kpis: [{ id: 'activation', label: 'Activation', kind: 'product', unit: 'percent', goodWhen: 'higher' }] } })
  })
  await page.goto('/org/acme/app?tab=goal')
  const edit = page.getByRole('button', { name: 'Edit target for Activation' })
  await expect(edit).toBeDisabled()
  await expect(edit).toHaveAccessibleDescription(/^A change of the target for Activation to 45% by Feb 1, 2027 waits for the root key's signature\. Until it is signed, the target stays 40%\. It is listed in the inbox\.$/)
  await page.getByRole('button', { name: LINE }).focus()
  await page.keyboard.press('Enter')
  await page.keyboard.press('Tab')
  const first = page.getByRole('dialog', { name: LINE }).getByRole('button', { name: /^Activation/ })
  await expect(first).toBeFocused()
  await page.keyboard.press('Enter')
  await expect(page.getByText('A change of the target for Activation to 45%')).toBeInViewport({ ratio: 1 })
})
