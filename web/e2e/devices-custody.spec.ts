import { mkdirSync } from 'node:fs'
import { expect, test, type APIRequestContext, type Page } from '@playwright/test'
import { behindInfo, pageScrollsSideways, resetNode, trackErrors, screenshot } from './helpers'

let errors: () => string[]

test.beforeEach(async ({ page, request }) => {
  await resetNode(request)
  errors = trackErrors(page)
})

test.afterEach(() => {
  expect(errors()).toEqual([])
})

/** What `agency device-add` does on the node's terminal, after the person compared the codes. */
async function confirmInTerminal(request: APIRequestContext, code: string): Promise<void> {
  expect((await request.post(`/__mock/device-add?code=${code}`)).status()).toBe(204)
}

/** Adds this browser through the node's terminal, as the owner's first device is added. */
async function addThisBrowser(page: Page, request: APIRequestContext, theme: string): Promise<void> {
  await page.goto(`/settings?item=browsers&theme=${theme}`)
  await page.getByRole('button', { name: 'Request registration' }).click()
  await expect(page.getByText(/Waiting for you to approve this device/)).toBeVisible()
  await confirmInTerminal(request, (await page.getByLabel('Pairing code of this device').textContent()) ?? '')
  await page.reload()
  await expect(page.getByText('this device', { exact: true })).toBeVisible()
}

/** A device that asks to be added saying it keeps its key in `custody`: a request to the node with a key made here, with the page's write token. */
async function otherDeviceAsks(page: Page, label: string, custody: string): Promise<void> {
  const status = await page.evaluate(
    async ({ label: name, custody: where }) => {
      const pair = (await crypto.subtle.generateKey('Ed25519', true, ['sign', 'verify'])) as CryptoKeyPair
      const publicKey = btoa(String.fromCharCode(...new Uint8Array(await crypto.subtle.exportKey('raw', pair.publicKey))))
      const token = document.querySelector('meta[name="agency-token"]')?.getAttribute('content') ?? ''
      const response = await fetch('/api/devices/requests', { method: 'POST', headers: { 'content-type': 'application/json', 'x-agency-token': token }, body: JSON.stringify({ label: name, publicKey, custody: where }) })
      return response.status
    },
    { label, custody },
  )
  expect(status).toBe(200)
}

const VIEWS = [
  { name: 'desktop', width: 1440, height: 900, theme: 'light' },
  { name: 'desktop', width: 1440, height: 900, theme: 'dark' },
  { name: 'phone', width: 390, height: 844, theme: 'light' },
  { name: 'phone', width: 390, height: 844, theme: 'dark' },
] as const

for (const view of VIEWS) {
  test(`shows what a device claims about where it keeps its key, in ${view.theme} at ${view.name} width`, async ({ page, request }) => {
    mkdirSync('e2e-screenshots', { recursive: true })
    await page.setViewportSize({ width: view.width, height: view.height })
    await page.goto(`/settings?item=browsers&theme=${view.theme}`)
    await behindInfo(page, 'About this device’s key', page.getByText(/This browser says its key is kept in “browser”/))
    await screenshot(page, { path: `e2e-screenshots/devices-custody-ask-${view.theme}-${view.name}.png`, fullPage: true, animations: 'disabled' })

    await addThisBrowser(page, request, view.theme)
    await otherDeviceAsks(page, 'Phone', 'hardware')
    await otherDeviceAsks(page, 'Tablet', 'browser')
    await page.reload()
    const phone = page.getByLabel('Pairing code of Phone').locator('xpath=ancestor::li')
    await expect(phone.getByText('It also needs the signature of the root key’s node.')).toBeVisible()
    await behindInfo(page, 'Why the root key’s node has to sign too', phone.getByText('This browser’s key counts as “browser”, which ranks below the requesting device’s “hardware”. Registration waits for the node holding the organization’s key to sign.'))
    await behindInfo(page, 'About the request of Phone', phone.getByText('This device says its key is kept in “hardware”. Agency cannot check this.'))
    // How a request reached the node is weighed before it is approved, so it is not behind the ⓘ.
    await expect(phone.getByText('How this request reached the node was not recorded.')).toBeVisible()
    await behindInfo(page, 'About the request of Tablet', page.getByText('This device says its key is kept in “browser”. Agency cannot check this.'))
    expect(await pageScrollsSideways(page)).toBe(false)
    expect(await page.evaluate(() => document.documentElement.dataset.theme)).toBe(view.theme)
    await screenshot(page, { path: `e2e-screenshots/devices-custody-approve-${view.theme}-${view.name}.png`, fullPage: true, animations: 'disabled' })
  })
}
