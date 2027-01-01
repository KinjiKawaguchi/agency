import { expect, test, type Page } from '@playwright/test'
import { enrolBrowser, resetNode } from './helpers'

// Many browsers and apps that ask to be registered: how far they push the page, where the finger and the keyboard are, and that nothing is approved without being opened.

const NAMES = ['Chrome (Mac)', 'The shared tablet in the office of the warehouse, the spare one', 'Safari (iPhone)', 'Firefox (Windows)']
/** The one that asked `n` times seven minutes ago. */
const asking = (n: number) => ({
  label: `${NAMES[n % NAMES.length]} ${n}`,
  publicKey: `ed25519:${String(n).padStart(43, 'A')}`,
  deviceId: `d-aaaabbbb${1000 + n}`,
  pairingCode: `aaaa-bbbb-${1000 + n}`,
  requestedAt: new Date(Date.now() - n * 7 * 60_000).toISOString(),
})
const lineOf = (page: Page, n: number) => page.getByRole('button', { name: new RegExp(`^${asking(n).label.replaceAll(/[()]/g, '\\$&')} `) })
const approve = (page: Page) => page.getByRole('button', { name: 'The codes match: approve it' })

/** The settings with the requests of `state`, which a test changes as others come and go; and every change of devices that the page sends, which is taken. */
async function open(page: Page, request: Parameters<typeof resetNode>[0], waiting: readonly number[], size = { width: 1280, height: 900 }) {
  const state = { waiting, sent: [] as string[] }
  await resetNode(request, { chart: 'sample' })
  await page.setViewportSize(size)
  await enrolBrowser(page, request)
  await page.route('**/api/devices', async (route) => {
    if (route.request().method() !== 'GET') return route.fallback()
    const response = await route.fetch()
    return route.fulfill({ response, json: { ...(await response.json()), requests: state.waiting.map(asking) } })
  })
  await page.route('**/api/devices/changes', (route) => {
    state.sent.push(route.request().postData() ?? '')
    return route.fulfill({ json: { outcome: 'applied' } })
  })
  await page.goto('/settings?item=browsers')
  await expect(page.getByRole('heading', { name: 'Added devices' })).toBeVisible()
  await expect(page.getByRole('heading', { name: 'Waiting for your approval' })).toBeVisible()
  return state
}
const forty = Array.from({ length: 40 }, (_, n) => n + 1)

for (const [name, size] of [['wide', { width: 1280, height: 900 }], ['on a phone', { width: 390, height: 844 }]] as const) {
  test(`forty that ask leave the registered ones in sight, ${name}`, async ({ page, request }) => {
    await open(page, request, forty, size)
    const list = page.getByRole('list', { name: 'Waiting for your approval' })
    await expect(list.getByRole('button')).toHaveCount(40)
    expect((await list.boundingBox())!.height).toBeCloseTo(249, 1)
    await expect(page.getByRole('heading', { name: 'Added devices' })).toBeInViewport()
    await expect(page.getByText('this device')).toBeInViewport()
    await expect(approve(page)).toHaveCount(0)
    await expect(page.getByText(/aaaa-bbbb-/)).toHaveCount(0)
  })
}

test('the registered ones are reached by the keyboard, past the lines, which approve nothing', async ({ page, request }) => {
  const state = await open(page, request, forty)
  await lineOf(page, 1).focus()
  for (let n = 2; n <= 40; n += 1) await page.keyboard.press('Tab')
  await expect(lineOf(page, 40)).toBeFocused()
  await expect(lineOf(page, 40)).toBeInViewport()
  await page.keyboard.press('Tab')
  await expect(page.getByRole('heading', { name: 'Added devices' }).locator('xpath=..').locator(':focus')).toHaveCount(1)
  expect(state.sent).toEqual([])
})

for (const [name, waiting] of [['two wait, the first is approved', [1, 2]], ['one waits and is approved as another one begins to ask', [1]]] as const) test(`${name}, and a second press at the same place approves nothing`, async ({ page, request }) => {
  const state = await open(page, request, waiting)
  if (waiting.length > 1) await lineOf(page, 1).click()
  await approve(page).scrollIntoViewIfNeeded()
  const at = (await approve(page).boundingBox())!
  const press = () => page.mouse.click(at.x + at.width / 2, at.y + at.height / 2)
  await press()
  await expect.poll(() => state.sent.length).toBeGreaterThan(0)
  state.waiting = [2]
  // Again and again at that place, while the card goes and after it.
  const until = Date.now() + 6000
  while (Date.now() < until) {
    await press()
    await page.waitForTimeout(40)
  }
  await expect(lineOf(page, 1)).toHaveCount(0)
  await expect(lineOf(page, 2)).toHaveAttribute('aria-expanded', 'false')
  await expect(approve(page)).toHaveCount(0)
  // Presses that come before the card shows that it is on its way may send the same approval again; none is for the other one.
  expect(state.sent.filter((change) => !change.includes(asking(1).deviceId))).toEqual([])
})

// In the tall window the whole page is in sight, so that there is nothing to scroll by until the page makes room.
for (const [name, size] of [['wide', { width: 1280, height: 900 }], ['on a phone', { width: 390, height: 844 }], ['in a tall window', { width: 1280, height: 1600 }]] as const) {
  for (const from of ['the top', 'its approval'] as const) {
    test(`a card stays where it is on the screen when others begin to ask, seen from ${from}, ${name}`, async ({ page, request }) => {
      const state = await open(page, request, [5], size)
      await expect(approve(page)).toHaveCount(1)
      await page.waitForTimeout(800)
      if (from === 'its approval') await approve(page).scrollIntoViewIfNeeded()
      const before = (await approve(page).boundingBox())!
      for (const waiting of [[1, 5], [1, 2, 3, 5], [2, 3, 5]]) {
        state.waiting = waiting
        await expect(lineOf(page, waiting[0]!)).toBeAttached({ timeout: 15_000 })
        if (!waiting.includes(1)) await expect(lineOf(page, 1)).toHaveAttribute('aria-disabled', 'true', { timeout: 15_000 })
        else await expect(page.getByRole('list', { name: 'Waiting for your approval' }).getByRole('button')).toHaveCount(waiting.length, { timeout: 15_000 })
        await page.waitForTimeout(500)
        expect(Math.abs((await approve(page).boundingBox())!.y - before.y)).toBeLessThanOrEqual(1)
      }
      await expect(lineOf(page, 5)).toHaveAttribute('aria-expanded', 'true')
      expect(state.sent).toEqual([])
      // The page is as long as what it holds again once the card is closed.
      const given = () => page.evaluate(() => document.body.style.minHeight)
      if (name === 'in a tall window') expect(await given()).not.toBe('')
      await lineOf(page, 5).click()
      await expect.poll(given).toBe('')
    })
  }
}
