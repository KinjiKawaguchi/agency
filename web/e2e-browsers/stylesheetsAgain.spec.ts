import { expect, test, type Page } from '@playwright/test'
import { readFileSync } from 'node:fs'
import { stripTypeScriptTypes } from 'node:module'
import { join } from 'node:path'

// Whether a browser paints a page while a stylesheet that a script put into it still waits differs between engines, so the app's
// `stylesheetsAgain` runs in each of them, on a small page laid out as the built app's is. Every request is answered here: no server runs.
const AGAIN = stripTypeScriptTypes(readFileSync(join(import.meta.dirname, '..', 'src', 'app', 'stylesheetsAgain.ts'), 'utf8'))
const HTML = `<!doctype html><html><head><title>Agency</title><script type="module" crossorigin src="/main.js"></script>
<link rel="stylesheet" crossorigin href="/assets/index.css"></head><body><div id="root"></div></body></html>`
const MAIN = `import { stylesheetsAgain } from '/again.js'
await fetch('/started')
const draw = () => { document.getElementById('root').innerHTML = '<a href="/settings">Settings</a>' }
const styles = stylesheetsAgain()
if (styles === undefined) draw()
else void styles.then(draw)`

/**
 * Opens the page. The browser's own requests for the stylesheet, of which Firefox makes two, arrive or are dropped; the ones the script makes wait for `isAnswered`.
 * Returns how many the script has made.
 */
async function open(page: Page, own: 'arrive' | 'drop', isAnswered = Promise.resolve()): Promise<() => number> {
  let hasStarted = false
  let asked = 0
  const styles = { contentType: 'text/css', body: '* { box-sizing: border-box }' }
  await page.route('**/*', async (route) => {
    const { pathname } = new URL(route.request().url())
    if (pathname === '/') return route.fulfill({ contentType: 'text/html', body: HTML })
    if (pathname === '/main.js') return route.fulfill({ contentType: 'text/javascript', body: MAIN })
    if (pathname === '/again.js') return route.fulfill({ contentType: 'text/javascript', body: AGAIN })
    if (pathname === '/started') {
      hasStarted = true
      return route.fulfill({ body: '' })
    }
    if (pathname !== '/assets/index.css') return route.fulfill({ status: 404, body: '' })
    if (!hasStarted) return own === 'arrive' ? route.fulfill(styles) : route.abort('internetdisconnected')
    asked += 1
    await isAnswered
    return route.fulfill(styles)
  })
  // The page's own load ends only with the stylesheet, so it is not waited for.
  await page.goto('http://page.test/', { waitUntil: 'commit' })
  return () => asked
}

const entry = (page: Page) => page.getByRole('link', { name: 'Settings' })
const boxSizing = (page: Page) => entry(page).evaluate((element) => getComputedStyle(element).boxSizing)

/** The app is there, and the browser has put it on the screen within five seconds of the page's start: a box alone may be there while the painting still waits. */
async function expectPainted(page: Page) {
  await expect(entry(page)).toBeVisible({ timeout: 10_000 })
  const paintedAt = () => page.evaluate(() => performance.getEntriesByName('first-contentful-paint')[0]?.startTime)
  await expect.poll(async () => (await paintedAt()) ?? Number.POSITIVE_INFINITY).toBeLessThan(5000)
}

test('a page whose stylesheet arrives is painted with it, and asks for nothing again', async ({ page }) => {
  const asked = await open(page, 'arrive')
  await expectPainted(page)
  expect(await boxSizing(page)).toBe('border-box')
  expect(asked()).toBe(0)
})

test('a stylesheet that was dropped is asked for again, and the page is painted with it', async ({ page }) => {
  const asked = await open(page, 'drop')
  await expectPainted(page)
  expect(await boxSizing(page)).toBe('border-box')
  expect(asked()).toBe(1)
})

test('the page is painted while the new request is not answered, and takes the styles when it is', async ({ page }) => {
  let answer = (): void => undefined
  const asked = await open(page, 'drop', new Promise((resolve) => (answer = resolve)))
  await expectPainted(page)
  expect(await boxSizing(page)).toBe('content-box')
  answer()
  await expect.poll(() => boxSizing(page)).toBe('border-box')
  expect(asked()).toBe(1)
})
