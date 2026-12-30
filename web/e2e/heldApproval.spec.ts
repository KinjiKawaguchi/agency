import { mkdirSync } from 'node:fs'
import { expect, test } from '@playwright/test'
import { enrolBrowser, resetNode, screenshot, trackErrors } from './helpers'

let errors: () => string[]

test.beforeEach(async ({ page, request }) => {
  await resetNode(request, { rootApprovals: true })
  errors = trackErrors(page)
  mkdirSync('e2e-screenshots', { recursive: true })
})

test.afterEach(() => {
  expect(errors()).toEqual([])
})

test('the owner approves a held change from this browser, and the root’s node signs it', async ({ page, request }) => {
  await enrolBrowser(page, request)
  await page.goto('/desk')
  await page.getByRole('option', { name: /take the target for/ }).click()
  await page.getByRole('button', { name: 'Approve', exact: true }).click()
  await page.getByRole('button', { name: 'Approve here' }).click()
  const sheet = page.getByRole('dialog', { name: 'Approve this change' })
  await expect(sheet.getByText('Take a target off')).toBeVisible()
  await screenshot(page, { path: 'e2e-screenshots/held-approval-sheet.png' })
  await sheet.getByRole('button', { name: 'Approve' }).click()
  await expect(page.getByText('The root’s node signed the change as version 3 of Acme.')).toBeVisible()
  await screenshot(page, { path: 'e2e-screenshots/held-approval-signed.png' })
})

test('one by one confirms an organization change before signing and offers no undo', async ({ page, request }) => {
  await page.clock.install()
  await enrolBrowser(page, request)
  await page.goto('/desk')
  await page.getByRole('option', { name: /take the target for/ }).waitFor()
  await page.getByRole('button', { name: 'One by one' }).click()
  const run = page.getByRole('dialog', { name: 'One by one' })
  const title = run.getByRole('heading', { level: 2 })
  for (let turn = 0; turn < 6; turn += 1) {
    await expect(title).toBeVisible()
    const before = await title.innerText()
    if (/take the target for/i.test(before)) break
    await run.getByRole('button', { name: /^Skip/ }).click()
    await expect(title).not.toHaveText(before)
  }
  await expect(title).toHaveText(/take the target for/i)
  let approvals = 0
  page.on('request', (call) => {
    if (call.method() === 'POST' && call.url().endsWith('/approve')) approvals += 1
  })
  await run.getByRole('button', { name: 'Approve here' }).click()
  const sheet = page.getByRole('dialog', { name: 'Approve this change' })
  await expect(sheet.getByText('Take a target off')).toBeVisible()
  expect(approvals).toBe(0)
  // Stop browser time at confirmation. Approval must reach the node before any undo timer can run.
  await page.clock.pauseAt(new Date(await page.evaluate(() => Date.now()) + 1000))
  await sheet.getByRole('button', { name: 'Approve' }).click()
  await expect.poll(() => approvals).toBe(1)
  await page.clock.resume()
  await expect(run.getByText('Approved', { exact: true })).toBeVisible()
  expect(approvals).toBe(1)
  await expect(run.getByRole('button', { name: /^Undo/ })).toHaveCount(0)
})

test('a device added waits for a device whose key the hardware keeps, in Japanese too', async ({ page, request }) => {
  await enrolBrowser(page, request)
  await page.goto('/desk?lang=ja')
  await page.getByRole('option', { name: /iPhone/ }).click()
  await expect(page.getByText(/鍵をハードウェアに置くブラウザやアプリが必要です/)).toBeVisible()
  await expect(page.getByRole('button', { name: '承認する', exact: true })).toHaveCount(0)
  await expect(page.getByRole('button', { name: 'ここで承認する' })).toHaveCount(0)
  await screenshot(page, { path: 'e2e-screenshots/held-approval-needs-hardware-ja.png' })
})
