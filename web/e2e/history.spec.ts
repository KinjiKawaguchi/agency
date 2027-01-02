import { mkdirSync } from 'node:fs'
import { expect, test } from '@playwright/test'
import { pageScrollsSideways, resetNode, stickingOut, trackErrors, screenshot } from './helpers'

const DIRECTORY = 'e2e-screenshots'
const VIEWPORTS = [
  { name: 'desktop', width: 1280, height: 900 },
  { name: 'phone', width: 390, height: 844 },
] as const

let errors: () => string[]

test.beforeEach(({ page }) => {
  mkdirSync(DIRECTORY, { recursive: true })
  errors = trackErrors(page)
})

test.afterEach(() => {
  expect(errors()).toEqual([])
})

for (const theme of ['light', 'dark'] as const) {
  for (const viewport of VIEWPORTS) {
    test(`shows the owner an org’s history, with a gap, a version compared across it and a signature not checked, in ${theme} at ${viewport.name} width`, async ({ page, request }) => {
      await resetNode(request, { history: 3 })
      await page.setViewportSize({ width: viewport.width, height: viewport.height })
      await page.goto(`/org?page=history&theme=${theme}`)
      await expect(page.getByRole('article').getByRole('heading', { level: 2, name: 'History' }).first()).toBeVisible()
      await expect(page.getByText('No record of #2')).toBeVisible()
      await expect(page.locator('.hs-change').first()).toHaveText('Bob addedMember')
      // The node's own sentences are a press away, in the window.
      await page.getByRole('button', { name: 'What the node recorded' }).first().click()
      await expect(page.getByText('add member bob ("Bob")')).toBeInViewport()
      await page.keyboard.press('Escape')
      await expect(page.getByText('add member bob ("Bob")')).toBeHidden()
      expect(await pageScrollsSideways(page)).toBe(false)
      expect(await stickingOut(page)).toEqual([])
      await screenshot(page, { path: `${DIRECTORY}/history-${theme}-${viewport.name}.png`, fullPage: true, animations: 'disabled' })
    })
  }
}

test('reads a long history whole, page after page, and lists it newest first', async ({ page, request }) => {
  await resetNode(request, { history: 230 })
  await page.goto('/org?page=history')
  const versions = page.getByText(/^#\d+$/)
  await expect(versions.first()).toHaveText('#230')
  // The one the node does not keep has a line of its own in place of a number.
  await expect(versions).toHaveCount(229)
  await expect(page.getByText('No record of #2')).toHaveCount(1)
  await expect(versions.last()).toHaveText('#1')
})

test('has no row in the menu, and opens the chart, on a node that does not report the history', async ({ page, request }) => {
  await resetNode(request, {})
  await page.goto('/org?page=history')
  await expect(page.getByRole('link', { name: 'Org chart' })).toHaveAttribute('aria-current', 'page')
  await expect(page.getByRole('link', { name: 'History' })).toHaveCount(0)
})

test('finds a change by its localized category when the row names the holder', async ({ page, request }) => {
  await resetNode(request, { history: 3 })
  await page.goto('/org?page=history&lang=ja')
  const device = page.locator('.hs-change').filter({ hasText: 'Laptop' })
  await expect(device).toBeVisible()
  await page.getByRole('searchbox').fill('ブラウザやアプリ')
  await expect(device).toBeVisible()
})

test('a history gap says which record is missing and which versions were compared', async ({ page, request }) => {
  await resetNode(request, { history: 3 })
  await page.goto('/org?page=history&lang=en')
  await page.getByRole('button', { name: 'No record of #2', exact: true }).click()
  const explanation = page.getByRole('dialog', { name: 'Why: No record of #2' })
  await expect(explanation).toHaveText('This node does not keep this record. Record #3 compares versions #1 and #3.')
})
