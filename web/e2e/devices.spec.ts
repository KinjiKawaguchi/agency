import { mkdirSync } from 'node:fs'
import { expect, test, type APIRequestContext, type Page } from '@playwright/test'
import { decisionsTaken, resetNode, trackErrors, screenshot, openHandled, openDecide } from './helpers'
import { withStandInRecognition } from './standInRecognition'

const CODE = /^[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}$/

let errors: () => string[]

test.beforeEach(async ({ page, request }) => {
  await resetNode(request)
  errors = trackErrors(page)
})

test.afterEach(() => {
  expect(errors()).toEqual([])
})

test('makes a key on first use, keeps the same one across reloads, and keeps it from being read out', async ({ page }) => {
  await withStandInRecognition(page)
  await page.goto('/desk')
  await page.getByRole('link', { name: 'Settings' }).click()
  await page.getByRole('link', { name: 'Browsers and apps that sign' }).click()
  const code = page.getByLabel('Pairing code of this device')
  await expect(code).toHaveText(CODE)
  const first = await code.textContent()

  await page.reload()
  await expect(code).toHaveText(first ?? '')

  // What the browser stored is a key pair whose private half cannot be exported.
  const exportable = await page.evaluate(async () => {
    const database = await new Promise<IDBDatabase>((resolve, reject) => {
      const opening = indexedDB.open('agency-device', 1)
      opening.onsuccess = () => resolve(opening.result)
      opening.onerror = () => reject(opening.error)
    })
    const pair = await new Promise<CryptoKeyPair>((resolve, reject) => {
      const reading = database.transaction('keys').objectStore('keys').get('device')
      reading.onsuccess = () => resolve(reading.result as CryptoKeyPair)
      reading.onerror = () => reject(reading.error)
    })
    const canExport = await crypto.subtle.exportKey('pkcs8', pair.privateKey).then(
      () => true,
      () => false,
    )
    return { extractable: pair.privateKey.extractable, canExport }
  })
  expect(exportable).toEqual({ extractable: false, canExport: false })
})

/** What `agency device-add` does on the node's terminal, after the person compared the codes. */
async function confirmInTerminal(request: APIRequestContext, code: string): Promise<void> {
  expect((await request.post(`/__mock/device-add?code=${code}`)).status()).toBe(204)
}

async function askToBeAdded(page: Page, label: string): Promise<string> {
  await page.goto('/devices')
  await page.getByRole('textbox', { name: 'Name for this device' }).fill(label)
  await page.getByRole('button', { name: 'Request registration' }).click()
  await expect(page.getByText(/Waiting for you to approve this device/)).toBeVisible()
  return (await page.getByLabel('Pairing code of this device').textContent()) ?? ''
}

test('asks to be added, is confirmed in the terminal, then signs a decision the node verifies', async ({ page, request }) => {
  const code = await askToBeAdded(page, 'Work laptop')
  expect(code).toMatch(CODE)
  // The account has no device yet: it says to approve on the node's machine, with the node's own command.
  await expect(page.getByText('/usr/local/bin/agency --dir /var/agency device-add')).toBeVisible()
  await expect(page.getByText(/Approve it from one of your devices/)).toHaveCount(0)
  await confirmInTerminal(request, code)
  // It asks again every few seconds while it waits.
  await expect(page.getByText('this device', { exact: true })).toBeVisible({ timeout: 10_000 })
  await expect(page.locator('.signers-facts')).toContainText(`d-${code.replaceAll('-', '')}`)

  await page.getByRole('link', { name: 'Inbox' }).click()
  await page.getByRole('option', { name: /Add a second frontend agent/ }).click()
  await (await openDecide(page)).locator('label.inbox-option').filter({ hasText: 'Approve' }).click()
  await page.getByRole('button', { name: 'Decide with “Approve”' }).click()
  // A browser that has not turned the confirmation off is asked first, as a first decision is.
  await page.getByRole('alertdialog', { name: 'Decide on “Approve”?' }).getByRole('button', { name: 'Decide' }).click()
  await decisionsTaken(page, request)

  // The mock node checked the signature of the browser's WebCrypto key over the canonical text.
  const accepted = (await (await request.get('/__mock/envelopes')).json()) as Array<{ signer: string; body: { target: string; kind: string } }>
  expect(accepted).toMatchObject([{ signer: `d-${code.replaceAll('-', '')}`, body: { kind: 'answer', target: 'r-20261124-113000-c3d4' } }])
  await expect((await openHandled(page)).getByRole('listitem').first()).toContainText('Chose “Approve”.')
})

test('confirms a second device from the first, by comparing codes', async ({ page, request, browser }) => {
  await confirmInTerminal(request, await askToBeAdded(page, 'Laptop'))
  await page.reload()
  await expect(page.getByText('this device', { exact: true })).toBeVisible()

  // A second browser profile is another device: its own IndexedDB, its own key.
  const phoneContext = await browser.newContext({ baseURL: page.url().replace(/\/(devices|settings).*$/, '') })
  try {
    const phone = await phoneContext.newPage()
    const phoneCode = await askToBeAdded(phone, 'Phone')
    // The account has a device now: it names it, and does not send the owner to the terminal.
    await expect(phone.getByText(/Approve it from one of your devices: Laptop\./)).toBeVisible()
    await expect(phone.getByText('/usr/local/bin/agency --dir /var/agency device-add')).toHaveCount(0)
    expect(phoneCode).not.toBe(await page.getByLabel('Pairing code of this device').textContent())

    await page.reload()
    await expect(page.getByLabel('Pairing code of Phone')).toHaveText(phoneCode)
    await page.getByRole('button', { name: 'The codes match: approve it' }).click()
    await expect(page.getByText('Phone is added.')).toBeVisible()
    await expect(page.getByLabel('Pairing code of Phone')).toHaveCount(0)

    await expect(phone.getByText('this device', { exact: true })).toBeVisible({ timeout: 10_000 })
    await expect(phone.getByRole('list').getByText('Laptop')).toBeVisible()
  } finally {
    await phoneContext.close()
  }
})

test('tells the owner on another screen that a device asks to be added, and marks the settings entry', async ({ page, request, browser }) => {
  await confirmInTerminal(request, await askToBeAdded(page, 'Laptop'))
  await page.goto('/desk')
  await expect(page.getByRole('heading', { level: 1, name: 'Inbox' })).toBeVisible()
  const phoneContext = await browser.newContext({ baseURL: page.url().replace(/\/desk.*$/, '') })
  try {
    await askToBeAdded(await phoneContext.newPage(), 'Phone')
    await page.evaluate(() => window.dispatchEvent(new Event('visibilitychange')))
    await expect(page.getByText('Phone asks to be added as a device.')).toBeVisible()
    await expect(page.getByRole('link', { name: 'Settings, 1 waiting to be approved' })).toBeVisible()
  } finally {
    await phoneContext.close()
  }
})

// The states of the flow, kept as screenshots next to those of the screens.
const VIEWS = [
  { name: 'desktop', width: 1440, height: 900, theme: 'light' },
  { name: 'phone', width: 390, height: 844, theme: 'dark' },
] as const

for (const view of VIEWS) {
  test(`shows the devices flow in ${view.theme} at ${view.name} width`, async ({ page, request, browser }) => {
    mkdirSync('e2e-screenshots', { recursive: true })
    const shoot = (state: string, target: Page) =>
      screenshot(target, { path: `e2e-screenshots/devices-${state}-${view.theme}-${view.name}.png`, fullPage: true, animations: 'disabled' })
    await page.setViewportSize({ width: view.width, height: view.height })
    await page.goto(`/settings?item=browsers&theme=${view.theme}`)
    await expect(page.getByRole('button', { name: 'Request registration' })).toBeVisible()
    await shoot('not-added', page)

    await page.getByRole('textbox', { name: 'Name for this device' }).fill('Work laptop')
    await page.getByRole('button', { name: 'Request registration' }).click()
    await expect(page.getByText(/Waiting for you to approve this device/)).toBeVisible()
    await shoot('waiting', page)

    await confirmInTerminal(request, (await page.getByLabel('Pairing code of this device').textContent()) ?? '')
    await page.reload()
    await expect(page.getByText('this device', { exact: true })).toBeVisible()

    const phoneContext = await browser.newContext({ baseURL: new URL(page.url()).origin })
    try {
      await askToBeAdded(await phoneContext.newPage(), 'Phone')
      await page.reload()
      await expect(page.getByRole('button', { name: 'The codes match: approve it' })).toBeVisible()
      await shoot('confirm', page)
    } finally {
      await phoneContext.close()
    }
  })
}
