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

test('a device added waits for a device whose key the hardware keeps, in Japanese too', async ({ page, request }) => {
  await enrolBrowser(page, request)
  await page.goto('/desk?lang=ja')
  await page.getByRole('option', { name: /iPhone/ }).click()
  await expect(page.getByText(/鍵をハードウェアに置くブラウザやアプリが必要です/)).toBeVisible()
  await expect(page.getByRole('button', { name: '承認する', exact: true })).toHaveCount(0)
  await expect(page.getByRole('button', { name: 'ここで承認する' })).toHaveCount(0)
  await screenshot(page, { path: 'e2e-screenshots/held-approval-needs-hardware-ja.png' })
})
