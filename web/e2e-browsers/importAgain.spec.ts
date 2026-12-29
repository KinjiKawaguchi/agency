import { expect, test, type Page } from '@playwright/test'

// Every page and every part that loads on demand is asked for again after its files did not come (`src/shared/lib/`), which helps only where the browser asks the server
// again for a module whose `import()` failed, and does not keep the failure. That differs between engines, and may differ by the way it failed: a connection that drops,
// an error from what stands before the node, the node's 404 for a file that it does not have, or a page in the file's place, which something before the node may give.
// Every request is answered here: no server runs.
const MAIN = `const out = []
for (let i = 0; i < 4; i += 1) {
  out.push(await import('/part.js').then((module) => module.word, () => 'failed'))
  await new Promise((done) => setTimeout(done, 100))
}
document.getElementById('root').textContent = out.join(' ')`
const HTML = '<!doctype html><title>Agency</title><div id="root"></div><script type="module" src="/main.js"></script>'

type Answer = 'drop' | { status: number; contentType: string; body: string }
const PAGE = { contentType: 'text/html', body: '<!doctype html><title>Another page</title>' }
const FAILURES: ReadonlyArray<readonly [name: string, answer: Answer]> = [
  ['a connection that drops', 'drop'],
  ['a 502 with a page', { ...PAGE, status: 502 }],
  ['a 503 that is a script', { status: 503, contentType: 'text/javascript', body: "export const word = 'an error'" }],
  ['a 404 with a page', { ...PAGE, status: 404 }],
  ['a page in place of the file', { ...PAGE, status: 200 }],
]

/** Opens a page that asks four times for a part. The first `times` requests for `failing` fail with `answer`; returns how many requests there were for it. */
async function open(page: Page, failing: string, answer: Answer, times: number): Promise<() => number> {
  let asked = 0
  const files: Record<string, string> = {
    '/main.js': MAIN,
    '/part.js': "export { word } from '/below.js'",
    '/below.js': "export const word = 'came'",
  }
  await page.route('**/*', (route) => {
    const { pathname } = new URL(route.request().url())
    if (pathname === '/') return route.fulfill({ contentType: 'text/html', body: HTML })
    if (pathname === failing) asked += 1
    if (pathname === failing && asked <= times) return answer === 'drop' ? route.abort('connectionreset') : route.fulfill(answer)
    const body = files[pathname]
    return body === undefined ? route.fulfill({ status: 404, body: '' }) : route.fulfill({ contentType: 'text/javascript', body })
  })
  await page.goto('http://page.test/')
  return () => asked
}

for (const [name, answer] of FAILURES) {
  test(`a part whose own file failed twice, by ${name}, comes at the next try`, async ({ page }) => {
    const asked = await open(page, '/part.js', answer, 2)
    await expect(page.locator('#root')).toHaveText('failed failed came came')
    expect(asked()).toBe(3)
  })

  test(`a part that needs a file which failed twice, by ${name}, comes at the next try`, async ({ page }) => {
    const asked = await open(page, '/below.js', answer, 2)
    await expect(page.locator('#root')).toHaveText('failed failed came came')
    expect(asked()).toBe(3)
  })
}

test('a part whose file always fails never comes, so that the tests above see a failure', async ({ page }) => {
  await open(page, '/part.js', 'drop', Number.POSITIVE_INFINITY)
  await expect(page.locator('#root')).toHaveText('failed failed failed failed')
})
