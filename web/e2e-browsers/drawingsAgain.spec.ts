import { expect, test, type Page } from '@playwright/test'
import { readFileSync } from 'node:fs'
import { stripTypeScriptTypes } from 'node:module'
import { join } from 'node:path'

// Whether a browser asks again for a module whose `import()` failed differs between engines, so the app's own `fetchPageIcons` runs in each of them, with the file of the
// drawings standing as a small module. Every request is answered here: no server runs.
const source = (path: string): string => stripTypeScriptTypes(readFileSync(join(import.meta.dirname, '..', 'src', path), 'utf8'))
const PAGE_ICONS = source('icons/pageIcons.ts')
  .replace("'@/shared/lib/loadOnce'", "'/loadOnce.js'")
  .replace("'@/shared/lib/loading/askAgain'", "'/askAgain.js'")
  .replace("import('./pageDrawings')", "import('/pageDrawings.js')")
const LOAD_ONCE = source('shared/lib/loadOnce.ts')
const ASK_AGAIN = source('shared/lib/loading/askAgain.ts')
const MAIN = `import { fetchPageIcons, pageDrawings } from '/pageIcons.js'
const show = (word) => { document.getElementById('root').textContent = word }
await fetchPageIcons().then(() => show(pageDrawings()), () => show('did not come'))`

const script = (body: string) => ({ contentType: 'text/javascript', body })

/** Opens a page that asks for the drawings as the app does, dropping the first `times` requests for their file; returns how many requests there were. */
async function open(page: Page, times: number): Promise<() => number> {
  let asked = 0
  await page.route('**/*', (route) => {
    const { pathname } = new URL(route.request().url())
    if (pathname === '/') return route.fulfill({ contentType: 'text/html', body: '<!doctype html><title>Agency</title><div id="root"></div><script type="module" src="/main.js"></script>' })
    if (pathname === '/main.js') return route.fulfill(script(MAIN))
    if (pathname === '/pageIcons.js') return route.fulfill(script(PAGE_ICONS))
    if (pathname === '/loadOnce.js') return route.fulfill(script(LOAD_ONCE))
    if (pathname === '/askAgain.js') return route.fulfill(script(ASK_AGAIN))
    if (pathname !== '/pageDrawings.js') return route.fulfill({ status: 404, body: '' })
    asked += 1
    return asked <= times ? route.abort('connectionreset') : route.fulfill(script("export const drawings = 'came'"))
  })
  await page.goto('http://page.test/')
  return () => asked
}

for (const [times, word] of [[1, 'once'], [2, 'twice']] as const) {
  test(`the drawings of the icons are asked for again when their file is dropped ${word}`, async ({ page }) => {
    const asked = await open(page, times)
    await expect(page.locator('#root')).toHaveText('came')
    expect(asked()).toBe(times + 1)
  })
}
