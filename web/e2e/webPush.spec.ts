import { mkdirSync } from 'node:fs'
import { expect, test } from '@playwright/test'
import { resetNode, screenshot } from './helpers'

const DIRECTORY = 'e2e-screenshots'

/** The headless browser has refused notifications before anyone is asked; a person's browser has not, so the page is told it can still ask. */
const askable = (): void => {
  Object.defineProperty(Notification, 'permission', { get: () => 'default' })
}

// What the real worker, served by the built client, needs and gives. A real push service is not reachable from the test
// browser, so subscribing itself is covered by the unit tests; here the card, and the worker's notice module, are looked at.

test('serves the notice module the worker imports, as a script, and the worker still takes control', async ({ page, request }) => {
  await resetNode(request)
  const module = await request.get('/push-notice.js')
  expect(module.headers()['content-type']).toMatch(/javascript/)
  expect(await module.text()).toContain('AgencyNotice')
  await page.goto('/settings?item=node')
  await page.evaluate(async () => {
    await navigator.serviceWorker.ready
  })
  await page.reload()
  await expect.poll(() => page.evaluate(() => navigator.serviceWorker.controller !== null)).toBe(true)
})

for (const [theme, width, height] of [['light', 1100, 900], ['dark', 390, 844]] as const) {
  test(`offers one switch for this browser, off until it is pressed, in ${theme} at ${width}px`, async ({ page, request }) => {
    await page.addInitScript(askable)
    mkdirSync(DIRECTORY, { recursive: true })
    await resetNode(request, { webPush: true })
    await page.setViewportSize({ width, height })
    await page.goto(`/settings?item=notices&theme=${theme}`)
    await expect(page.getByRole('switch')).toHaveCount(1)
    await expect(page.getByRole('switch', { name: 'Get notifications in this browser' })).not.toBeChecked()
    await screenshot(page, { path: `${DIRECTORY}/web-push-off-${theme}-${width}.png`, fullPage: true, animations: 'disabled' })
    expect(await page.evaluate(() => document.documentElement.scrollWidth <= window.innerWidth)).toBe(true)
  })
}

test('says how to allow notifications in a browser that blocks them, and cannot be turned on there', async ({ page, request }) => {
  // The headless browser has refused them before anyone is asked, which is the case itself.
  await resetNode(request, { webPush: true })
  // The headless browser does not call itself Chrome; told to, the page shows the picture of where to press.
  await page.addInitScript(() => Object.defineProperty(navigator, 'userAgentData', { value: { brands: [{ brand: 'Google Chrome', version: '143' }], mobile: false } }))
  await page.setViewportSize({ width: 390, height: 844 })
  await page.goto('/settings?item=notices')
  await expect(page.getByRole('switch', { name: 'Get notifications in this browser' })).toBeDisabled()
  const how = page.getByRole('button', { name: 'The browser blocks notifications. Details' })
  await how.click()
  const box = page.getByRole('dialog', { name: 'The browser blocks notifications. Details' })
  await expect(box).toContainText('Turn on “Notifications”')
  await expect(box).toBeInViewport({ ratio: 1 })
  mkdirSync(DIRECTORY, { recursive: true })
  await screenshot(page, { path: `${DIRECTORY}/web-push-blocked-390.png`, animations: 'disabled' })
  await page.keyboard.press('Escape')
  await expect(box).toBeHidden()
})

// A real push service is not reachable from the test browser, so the browser is made to hold a subscription, which the
// page tells the node (as it does on every open): the node's mock answers with what it has come to know of it.
const holdsASubscription = (key: string): void => {
  Object.defineProperty(Notification, 'permission', { get: () => 'granted' })
  const bytes = Uint8Array.from(atob(key.replace(/-/g, '+').replace(/_/g, '/')), (character) => character.charCodeAt(0))
  const subscription = {
    endpoint: 'https://push.example/abcdefgh',
    options: { applicationServerKey: bytes.buffer },
    toJSON: () => ({ endpoint: 'https://push.example/abcdefgh', keys: { p256dh: 'P', auth: 'A' } }),
    unsubscribe: async () => true,
  }
  PushManager.prototype.getSubscription = async () => subscription as unknown as PushSubscription
}

for (const [theme, width, height] of [['light', 1100, 900], ['dark', 390, 844]] as const) {
  test(`says plainly that a browser's notifications fail, in ${theme} at ${width}px`, async ({ page, request }) => {
    mkdirSync(DIRECTORY, { recursive: true })
    await resetNode(request, { webPush: true, webPushFailing: true })
    await page.addInitScript(holdsASubscription, 'BP4z9KsN6nGRTbVYI_c7VJSPQTBtkgcy27mlmlMoZIIgDll6e3vCYLocInmYWAmS6TlzAC8wEqKK6PBru3jl7A8')
    await page.setViewportSize({ width, height })
    await page.goto(`/settings?item=notices&theme=${theme}`)
    await expect(page.getByText('The last notification did not arrive.')).toBeVisible()
    await page.getByRole('button', { name: 'The last notification did not arrive. Details' }).click()
    await expect(page.getByText(/^The notification service run by the browser’s maker did not accept the notification from/)).toBeInViewport({ ratio: 1 })
    await expect(page.getByRole('switch', { name: 'Get them while Agency is closed too' })).toBeChecked()
    await screenshot(page, { path: `${DIRECTORY}/web-push-failing-${theme}-${width}.png`, fullPage: true, animations: 'disabled' })
    expect(await page.evaluate(() => document.documentElement.scrollWidth <= window.innerWidth)).toBe(true)
  })
}

