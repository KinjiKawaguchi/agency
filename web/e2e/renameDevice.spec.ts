import { mkdirSync } from 'node:fs'
import { expect, test } from '@playwright/test'
import { enrolBrowser, pageScrollsSideways, resetNode, trackErrors, screenshot } from './helpers'

const DIRECTORY = 'e2e-screenshots'
const VIEWPORTS = [
  { name: 'desktop', width: 1280, height: 900 },
  { name: 'phone', width: 390, height: 844 },
] as const

let errors: () => string[]

test.beforeEach(async ({ page, request }) => {
  mkdirSync(DIRECTORY, { recursive: true })
  await resetNode(request, { laptop: true, deviceRename: true })
  errors = trackErrors(page)
})

test.afterEach(() => {
  expect(errors()).toEqual([])
})

for (const theme of ['light', 'dark'] as const) {
  for (const viewport of VIEWPORTS) {
    test(`renames a device from its row and shows the new name, in ${theme} at ${viewport.name} width`, async ({ page, request }) => {
      await page.setViewportSize({ width: viewport.width, height: viewport.height })
      await enrolBrowser(page, request)
      await page.goto(`/settings?item=browsers&theme=${theme}`)
      await page.getByRole('button', { name: 'Rename Work laptop' }).click()
      const field = page.getByRole('textbox', { name: 'Name', exact: true })
      await expect(field).toHaveValue('Work laptop')
      await field.fill('Kitchen tablet')
      expect(await pageScrollsSideways(page)).toBe(false)
      await screenshot(page, { path: `${DIRECTORY}/rename-device-${theme}-${viewport.name}.png`, animations: 'disabled' })
      await page.getByRole('button', { name: 'Save' }).click()
      await expect(page.getByText('Renamed to Kitchen tablet.')).toBeVisible()
      await expect(page.getByRole('button', { name: 'Rename Kitchen tablet' })).toBeVisible()
      const listed = (await (await request.get('/api/devices')).json()) as { orgs: Array<{ devices: Array<{ label: string }> }> }
      expect(listed.orgs.flatMap((org) => org.devices.map((device) => device.label))).toContain('Kitchen tablet')
    })
  }
}

for (const viewport of VIEWPORTS) {
  test(`holds the room of the form while its files come, so that the devices under it stay where they are, at ${viewport.name} width`, async ({ page, request }) => {
    let release = (): void => undefined
    const held = new Promise<void>((resolve) => {
      release = resolve
    })
    await page.route(/\/assets\/RenameForm-[^/]*\.js$/, async (route) => {
      await held
      await route.continue()
    })
    await page.setViewportSize({ width: viewport.width, height: viewport.height })
    await enrolBrowser(page, request)
    await page.emulateMedia({ reducedMotion: 'reduce' })
    await page.goto('/settings?item=browsers')
    const row = page.locator('.signers-row', { has: page.getByRole('button', { name: 'Rename Work laptop' }) })
    await page.getByRole('button', { name: 'Rename Work laptop' }).click()
    await expect(row.getByRole('status')).toBeVisible()
    const before = await row.boundingBox()
    release()
    await expect(page.getByRole('textbox', { name: 'Name', exact: true })).toBeFocused()
    expect((await row.boundingBox())?.height).toBeCloseTo(before?.height ?? 0, 0)
  })
}
