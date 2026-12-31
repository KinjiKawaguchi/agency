import { expect, test } from '@playwright/test'
import { pageScrollsSideways, resetNode, trackErrors } from './helpers'

const VIEWPORTS = [{ name: 'desktop', width: 1280, height: 900 }, { name: 'phone', width: 390, height: 844 }] as const

let errors: () => string[]
test.beforeEach(({ page }) => { errors = trackErrors(page) })
test.afterEach(() => { expect(errors()).toEqual([]) })

for (const { name, ...viewport } of VIEWPORTS) {
  test(`the row of the organization folds by its arrow and opens the settings by its name, at ${name} width`, async ({ page, request }) => {
    await resetNode(request, { chart: 'sample' })
    await page.setViewportSize(viewport)
    await page.goto('/org?lang=en')
    const row = page.getByRole('button', { name: 'Acme', exact: true })
    const settings = page.getByRole('article', { name: 'Acme settings' })
    await page.getByRole('button', { name: 'Fold Acme' }).click()
    await expect(page.locator('.org-branch')).toHaveCSS('height', '0px')
    await expect(settings).toHaveCount(0)
    await page.getByRole('button', { name: 'Open Acme' }).press('Enter')
    await expect(page.getByRole('button', { name: 'Product', exact: true })).toBeVisible()
    await row.press('Enter')
    await expect(settings).toBeVisible()
    await expect(settings.getByRole('heading', { name: 'Acme settings' })).toBeInViewport()
    expect(await pageScrollsSideways(page)).toBe(false)
    await page.goBack()
    await expect(settings).toHaveCount(0)
    await row.click()
    await page.reload()
    await expect(settings).toBeVisible()
    await settings.getByRole('button', { name: name === 'phone' ? 'Back to the chart' : 'Close settings' }).click()
    await expect(settings).toHaveCount(0)
    await expect(row).toBeVisible()
  })

  test(`a team that is added at the top stands in the list, with the way to its approval in sight, at ${name} width`, async ({ page, request }) => {
    await resetNode(request, { chart: 'sample' })
    await page.setViewportSize(viewport)
    await page.goto('/org/acme?settings=true&lang=en')
    const settings = page.getByRole('article', { name: 'Acme settings' })
    await settings.getByRole('button', { name: 'Add a team' }).click()
    await page.getByRole('searchbox', { name: 'Team name' }).fill('Legal')
    await page.getByRole('searchbox', { name: 'Team name' }).press('Enter')
    await expect(settings.getByRole('button', { name: 'Undo adding Legal' })).toBeVisible()
    await expect(settings.getByRole('button', { name: 'Check' })).toBeInViewport({ ratio: 1 })
    expect(await pageScrollsSideways(page)).toBe(false)
    await settings.getByRole('button', { name: 'Check' }).click()
    await expect(page.getByRole('dialog', { name: 'Check the changes' }).getByText(/Legal/).first()).toBeVisible()
  })
}

test('the values have no mark, no field and no button for a member who does not hold the organization', async ({ page, request }) => {
  await resetNode(request, { chart: 'sample' })
  await page.route('**/api/me', async (route) => {
    const me = await (await route.fetch()).json() as { orgs: object[] }
    await route.fulfill({ json: { ...me, orgs: me.orgs.map((one) => ({ ...one, isRoot: false })) } })
  })
  await page.goto('/org/acme?settings=true&lang=en')
  const settings = page.getByRole('article', { name: 'Acme settings' })
  await expect(settings.getByRole('region', { name: 'Subteams' }).getByText('Product')).toBeVisible()
  await expect(settings.getByRole('tabpanel').getByRole('button')).toHaveCount(0)
  await expect(settings.getByRole('textbox')).toHaveCount(0)
})
