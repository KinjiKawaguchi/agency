import { expect, test, type Page } from '@playwright/test'
import { resetNode } from './helpers'
import { withStandInRecognition } from './standInRecognition'

// The machine's network changes while a page loads: the browser drops every file on its way. The page comes all the same, with no press.

test.use({ serviceWorkers: 'block' })

/**
 * Loses every file but those of the frame until the page was asked for `times` times, and lost each time. A try is known by the page's own styles: a build asks for them at every try, and for its
 * script only once they are here.
 */
async function lose(page: Page, styles: RegExp, times: number) {
  let lost = 0
  await page.route(/\/assets\/.+\.(js|css)$/, (route) => {
    const { pathname } = new URL(route.request().url())
    if (lost >= times || /\/index-[^/]+$/.test(pathname)) return route.continue()
    if (styles.test(pathname)) lost += 1
    return route.abort('internetdisconnected')
  })
  return () => lost
}

for (const { name, path, styles, shown, row } of [
  { name: 'the inbox', path: '/desk', styles: /\/DeskPage-[^/]+\.css$/, shown: (page: Page) => page.getByRole('main').getByRole('option').first(), row: 'Add a second frontend agent' },
  { name: 'the settings', path: '/settings?item=look', styles: /\/SettingsPage-[^/]+\.css$/, shown: (page: Page) => page.getByRole('main').getByRole('heading', { name: 'Display and input' }), row: 'Notifications' },
]) {
  test(`${name} comes by itself though its files are lost together, and lost again when they are asked for again`, async ({ page, request }) => {
    await resetNode(request)
    await withStandInRecognition(page)
    const lost = await lose(page, styles, 2)
    await page.goto(path)
    await expect(shown(page)).toBeVisible({ timeout: 10_000 })
    expect(lost()).toBe(2)
    await expect(page.getByText('could not be loaded')).toHaveCount(0)
    // The rows under the open entry of the menu are files of their own.
    await expect(page.getByRole('navigation', { name: 'Main menu' }).getByRole('link', { name: row })).toBeVisible()
  })
}
