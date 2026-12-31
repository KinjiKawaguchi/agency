import { expect, test } from '@playwright/test'
import { resetNode } from './helpers'

test.use({ serviceWorkers: 'block' })

test('phone team settings keeps its loading state, retry and way back in the visible pane', async ({ page, request }) => {
  await resetNode(request, { chart: 'sample' })
  await page.setViewportSize({ width: 390, height: 844 })
  let release: (() => void) | undefined
  const response = new Promise<void>((resolve) => { release = resolve })
  let loads = 0
  let available = false
  await page.route(/\/assets\/ChartEdit-[^/?]+\.js(?:\?.*)?$/, async (route) => {
    loads += 1
    await response
    if (available) await route.continue()
    else await route.abort('internetdisconnected')
  })

  await page.goto('/org/acme/app?lang=en')
  const gear = page.getByRole('button', { name: 'Settings of App', exact: true })
  await gear.click()
  const pane = page.locator('.team-slot')
  const back = pane.getByRole('button', { name: 'Back', exact: true })
  try {
    await expect.poll(() => loads).toBeGreaterThan(0)
    await expect(pane.locator('[aria-busy="true"]')).toBeVisible()
    await expect(back).toBeVisible()
  } finally {
    release?.()
  }

  const failure = pane.getByRole('alert').filter({ hasText: 'This part could not be loaded.' })
  await expect(failure).toBeVisible()
  await expect(failure.getByRole('button', { name: 'Load again', exact: true })).toBeVisible()
  await back.click()
  await expect(gear).toBeVisible()

  await gear.click()
  const retry = failure.getByRole('button', { name: 'Load again', exact: true })
  await expect(retry).toBeVisible()
  available = true
  await retry.click()
  await expect(pane.getByRole('textbox', { name: 'Name', exact: true })).toHaveValue('App')
})

test('phone settings of the organization say so on the page itself, and have the team that was added once the part is loaded', async ({ page, request }) => {
  await resetNode(request, { chart: 'sample' })
  await page.setViewportSize({ width: 390, height: 844 })
  let isAvailable = false
  await page.route(/\/assets\/ChartEdit-[^/?]+\.js(?:\?.*)?$/, (route) => (isAvailable ? route.continue() : route.fulfill({ status: 204 })))
  await page.goto('/org/acme?settings=true&lang=en')
  const settings = page.getByRole('article', { name: 'Acme settings' })
  await settings.getByRole('button', { name: 'Add a team' }).click()
  await page.getByRole('searchbox', { name: 'Team name' }).fill('Legal')
  await page.getByRole('searchbox', { name: 'Team name' }).press('Enter')
  const again = settings.getByRole('alert').getByRole('button', { name: 'Load again' })
  await expect(again).toBeVisible()
  isAvailable = true
  await again.click()
  await expect(settings.getByRole('button', { name: 'Undo adding Legal' })).toBeVisible()
})
