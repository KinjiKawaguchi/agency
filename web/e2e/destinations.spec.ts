import { mkdirSync } from 'node:fs'
import { expect, test, type Page } from '@playwright/test'
import { enrolBrowser, pageScrollsSideways, resetNode, trackErrors, screenshot } from './helpers'

const DIRECTORY = 'e2e-screenshots'
const VIEWPORTS = [
  { name: 'desktop', width: 1280, height: 900 },
  { name: 'phone', width: 390, height: 844 },
] as const

let errors: () => string[]

test.beforeEach(async ({ request }) => {
  mkdirSync(DIRECTORY, { recursive: true })
  await resetNode(request, { pushDevice: true, webPush: true })
})

test.afterEach(() => {
  expect(errors()).toEqual([])
})

/** What an app does when it registers: a token at the node, with the write token the page carries. */
async function registerApp(page: Page, label: string, token: string): Promise<void> {
  const status = await page.evaluate(
    async ({ label, token }) => {
      const writeToken = document.querySelector('meta[name="agency-token"]')?.getAttribute('content') ?? ''
      const reply = await fetch('/api/push/tokens', {
        method: 'POST',
        headers: { 'content-type': 'application/json', 'x-agency-token': writeToken },
        body: JSON.stringify({ token, environment: 'production', label }),
      })
      return reply.status
    },
    { label, token },
  )
  expect(status).toBe(200)
}

for (const theme of ['light', 'dark'] as const) {
  for (const viewport of VIEWPORTS) {
    test(`lists the devices that get notifications, and stops one at a press, in ${theme} at ${viewport.name} width`, async ({ page, request }) => {
      errors = trackErrors(page)
      await page.setViewportSize({ width: viewport.width, height: viewport.height })
      await enrolBrowser(page, request)
      await registerApp(page, 'Alice’s iPhone', 'ab'.repeat(32))
      await registerApp(page, 'Old iPad', 'cd'.repeat(32))
      await page.goto(`/settings?item=notices&theme=${theme}`)
      const list = page.getByRole('region', { name: 'Devices that get notifications' })
      await expect(list.getByRole('listitem')).toHaveCount(2)
      expect(await pageScrollsSideways(page)).toBe(false)
      await screenshot(page, { path: `${DIRECTORY}/destinations-${theme}-${viewport.name}.png`, fullPage: true, animations: 'disabled' })
      await list.getByRole('button', { name: 'Stop notifications to Old iPad' }).click()
      await expect(page.getByText('Old iPad no longer gets notifications.')).toBeVisible()
      await expect(list.getByText('Old iPad')).toHaveCount(0)
      await expect(list.getByText('Alice’s iPhone')).toBeVisible()
    })
  }
}
