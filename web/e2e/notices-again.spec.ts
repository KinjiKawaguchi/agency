import { expect, test, type Page } from '@playwright/test'
import { resetNode } from './helpers'

// The service worker would answer for the file it keeps; here the network is what answers.
test.use({ serviceWorkers: 'block' })

const askToBeAdded = async (page: Page, label: string): Promise<void> => {
  await page.goto('/settings?item=browsers')
  await page.getByRole('textbox', { name: 'Name for this device' }).fill(label)
  await page.getByRole('button', { name: 'Request registration' }).click()
  await expect(page.getByText(/Waiting for you to approve this device/)).toBeVisible()
}

test('tells what is new though the file of the notices was lost at every try of the first asking', async ({ page, request, browser }) => {
  await resetNode(request)
  // This browser is added, so that it can approve the one that asks next.
  await askToBeAdded(page, 'Laptop')
  const code = (await page.getByLabel('Pairing code of this device').textContent()) ?? ''
  expect((await request.post(`/__mock/device-add?code=${code}`)).status()).toBe(204)

  let isLost = true
  const asked = { lost: 0, given: 0 }
  await page.route(/\/assets\/Notices-[^/]+\.js$/, (route) => {
    asked[isLost ? 'lost' : 'given'] += 1
    return isLost ? route.abort('internetdisconnected') : route.continue()
  })
  await page.clock.install()
  await page.goto('/org')
  await expect(page.getByRole('heading', { level: 1, name: 'Units' })).toBeVisible()
  // The page stands without them. One asking is three tries.
  await expect(async () => {
    await page.clock.runFor(1_500)
    expect(asked.lost).toBeGreaterThanOrEqual(3)
  }).toPass()
  isLost = false
  await expect(async () => {
    await page.clock.runFor(5_000)
    expect(asked.given).toBe(1)
  }).toPass()

  const other = await browser.newContext()
  await askToBeAdded(await other.newPage(), 'Phone')
  // A notice stands for four and a half seconds: the clock is moved on by less, so that none comes and goes between two looks.
  await expect(async () => {
    await page.clock.runFor(1_000)
    await expect(page.getByText('Phone asks to be added as a device.')).toBeVisible({ timeout: 100 })
  }).toPass({ intervals: [50] })
  await other.close()
})
