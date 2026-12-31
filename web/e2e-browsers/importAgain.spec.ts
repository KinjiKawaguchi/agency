import { expect, test, type Page } from '@playwright/test'

// Every page and every part that loads on demand is asked for again after its files did not come (`src/shared/lib/`), which helps only where the browser asks the server
// again for a module whose `import()` failed, and does not keep the failure. That differs between engines, and may differ by the way it failed: a connection that drops,
// an error from what stands before the node, the node's 404 for a file that it does not have, or a page in the file's place, which something before the node may give.
// In WebKit a part comes again after its own file failed, and not after a file that it needs did, but where only the request ahead of it failed. The page loaded anew has it,
// but not where a page came in the place of the file asked for ahead, whether that page may be kept or not. So whatever asks again by itself has to say at some point that it did not come, and offer to load the page.
// Every request is answered here: no server runs.
const MAIN = `const out = []
for (let i = 0; i < 4; i += 1) {
  out.push(await import('/part.js').then((module) => module.word, () => 'failed'))
  await new Promise((done) => setTimeout(done, 100))
}
document.getElementById('root').textContent = out.join(' ')`
// The build asks for the files a part needs ahead of the part itself.
const AHEAD = `const link = document.createElement('link')
link.rel = 'modulepreload'
link.crossOrigin = ''
link.href = '/below.js'
document.head.append(link)
`
const HTML = '<!doctype html><title>Agency</title><div id="root"></div><script type="module" src="/main.js"></script>'

type Answer = 'drop' | { status: number; contentType: string; body: string; headers?: Record<string, string> }
const PAGE = { contentType: 'text/html', body: '<!doctype html><title>Another page</title>' }
const FAILURES: ReadonlyArray<readonly [name: string, answer: Answer]> = [
  ['a connection that drops', 'drop'],
  ['a 502 with a page', { ...PAGE, status: 502 }],
  ['a 503 that is a script', { status: 503, contentType: 'text/javascript', body: "export const word = 'an error'" }],
  ['a 404 with a page', { ...PAGE, status: 404 }],
  ['a page in place of the file', { ...PAGE, status: 200 }],
  ['a page in place of the file that is not to be kept', { ...PAGE, status: 200, headers: { 'cache-control': 'no-store' } }],
]

const NEVER = 'failed failed failed failed'
const AT_ONCE = 'came came came came'

/** Opens a page that asks four times for a part. The first `times` requests for `failing` fail with `answer`, until `mend` is called; `asked` says how many requests there were for it. */
async function open(page: Page, failing: string, answer: Answer, times: number, main = MAIN): Promise<{ asked: () => number; mend: () => void }> {
  let asked = 0
  let isMended = false
  const files: Record<string, string> = {
    '/main.js': main,
    '/part.js': "export { word } from '/below.js'",
    '/below.js': "export const word = 'came'",
  }
  await page.route('**/*', (route) => {
    const { pathname } = new URL(route.request().url())
    if (pathname === '/') return route.fulfill({ contentType: 'text/html', body: HTML })
    if (pathname === failing) asked += 1
    if (pathname === failing && asked <= times && !isMended) return answer === 'drop' ? route.abort('connectionreset') : route.fulfill(answer)
    const body = files[pathname]
    return body === undefined ? route.fulfill({ status: 404, body: '' }) : route.fulfill({ contentType: 'text/javascript', body })
  })
  await page.goto('http://page.test/')
  return { asked: () => asked, mend: () => { isMended = true } }
}

for (const [name, answer] of FAILURES) {
  test(`a part whose own file failed twice, by ${name}, comes at the next try`, async ({ page }) => {
    const { asked } = await open(page, '/part.js', answer, 2)
    await expect(page.locator('#root')).toHaveText('failed failed came came')
    expect(asked()).toBe(3)
  })

  test(`a part that needs a file which failed twice, by ${name}, comes at the next try, but in WebKit`, async ({ page, browserName }) => {
    const { asked, mend } = await open(page, '/below.js', answer, 2)
    if (browserName !== 'webkit') {
      await expect(page.locator('#root')).toHaveText('failed failed came came')
      return expect(asked()).toBe(3)
    }
    await expect(page.locator('#root')).toHaveText(NEVER)
    mend()
    await page.reload()
    await expect(page.locator('#root')).toHaveText(AT_ONCE)
  })

  test(`a part whose needed file was asked for ahead and failed once, by ${name}, comes, but in WebKit not where a page came in its place, nor with the page loaded anew`, async ({ page, browserName }) => {
    const { mend } = await open(page, '/below.js', answer, 1, AHEAD + MAIN)
    if (browserName !== 'webkit' || !name.startsWith('a page in place')) return expect(page.locator('#root')).toHaveText(/came came$/)
    await expect(page.locator('#root')).toHaveText(NEVER)
    mend()
    await page.reload()
    await expect(page.locator('#root')).toHaveText(NEVER)
  })

  test(`a part whose needed file was asked for ahead and failed there and once more, by ${name}, comes, but in WebKit`, async ({ page, browserName }) => {
    await open(page, '/below.js', answer, 2, AHEAD + MAIN)
    await expect(page.locator('#root')).toHaveText(browserName === 'webkit' ? NEVER : /came came$/)
  })
}

test('a part whose file always fails never comes, so that the tests above see a failure', async ({ page }) => {
  await open(page, '/part.js', 'drop', Number.POSITIVE_INFINITY)
  await expect(page.locator('#root')).toHaveText(NEVER)
})
