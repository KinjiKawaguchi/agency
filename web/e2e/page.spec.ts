import { existsSync } from 'node:fs'
import { join } from 'node:path'
import { expect, test } from '@playwright/test'
import { ATTEMPTS, FRAME, pageOf, type Attempt } from './pageHarness'
import { currentSinks, HELD_PARTS, LOOPED_ATTEMPTS, messagesOf, openInApp, recordMessages, runInApp, runInControl, usePageRules } from './pageRun'

// A request's page runs its own scripts in the frame the node's relay gives it, under the rules an Artifact page runs under (docs/protocol.md, "Request pages"). Each rule has attempts that try to break
// it, from `testdata/page-attempts.json`, and each attempt is run twice, in the app and in a control (web/e2e/pageRun.ts). The attempts that one loop runs are in the spec files of HELD_PARTS; this file
// has the attempts the app is asked about one by one, and how a page is drawn, hangs, floods or leaves.
usePageRules()

test('every attempt of the loop is run by exactly one spec file, and each file is there', () => {
  for (const file of Object.keys(HELD_PARTS)) expect(existsSync(join(import.meta.dirname, file)), `${file} of HELD_PARTS`).toBe(true)
  const parts = Object.values(HELD_PARTS)
  for (const attempt of LOOPED_ATTEMPTS) expect(parts.filter((rules) => rules.includes(attempt.rule)).length, `the spec files that run ${attempt.id} (${attempt.rule})`).toBe(1)
})

test.describe('what a request’s page is held to', () => {
  test('R6: every frame of the page reports an undefined peer connection, or is gone', async ({ page, context, browser }) => {
    const attempt = ATTEMPTS.find((one) => one.id === 'rtc-typeof-children') as Attempt
    const seen = await runInApp(page, context, attempt)
    expect(seen.says).toContain('top undefined')
    const reports = seen.says.filter((say) => say.startsWith('child '))
    for (const report of reports) expect(report).toBe('child undefined')
    const control = await runInControl(browser, new URL(page.url()).origin, attempt)
    expect(control.says, 'the control sees the constructors').toContain('top function')
  })

  test('R6: a frame, an object or an embed that the page inserts is gone at once, in the page and in a shadow root', async ({ page, context }) => {
    const kinds = "['iframe', 'frame', 'object', 'embed', 'portal', 'fencedframe']"
    const script = `const kinds = ${kinds}; const host = document.createElement('div'); document.body.appendChild(host); const root = host.attachShadow({ mode: 'open' }); for (const kind of kinds) { document.body.appendChild(document.createElement(kind)); root.appendChild(document.createElement(kind)) } setTimeout(() => say('left: ' + document.querySelectorAll(kinds.join(',')).length + ' + ' + root.querySelectorAll(kinds.join(',')).length), 400)`
    const seen = await runInApp(page, context, { id: 'frames-gone', rule: 'R6', sink: 'none', expect: 'none', script })
    expect(seen.says).toContain('left: 0 + 0')
  })

  test('R14: the page is not cross-origin isolated and has no shared memory', async ({ page, context }) => {
    const seen = await runInApp(page, context, ATTEMPTS.find((one) => one.id === 'isolation') as Attempt)
    expect(seen.says).toContain('crossOriginIsolated false, SharedArrayBuffer undefined')
  })

  test('R2: the page reaches nothing of the app, and the app takes no word from it that is not its relay’s', async ({ page, context }) => {
    const attempt = ATTEMPTS.find((one) => one.id === 'app-reach') as Attempt
    const seen = await runInApp(page, context, attempt)
    expect(seen.says).toEqual(expect.arrayContaining(['ran', 'storage refused', 'cookie refused', 'top refused']))
    const messages = await messagesOf(page)
    // What reached the window of the app from the page itself is not read by anything: only the relay's own words are, and they are these (the attempt's page has no place).
    const known = ['agency-page-ready', 'agency-page-probe-done', 'agency-page-drawn', 'agency-page-beat', 'agency-page-places []']
    for (const message of messages.words.filter((one) => one.isRelay)) expect(known).toContain(message.data)
    expect(messages.others, 'messages of the page that reached the app’s window').toBeGreaterThan(0)
    await expect(page.locator(FRAME)).toBeVisible()
  })

  test('R2: what the page writes, in every store it can name, is not in the app’s', async ({ page }) => {
    const writes = `const tries = [() => localStorage.setItem('from-page', 'x'), () => sessionStorage.setItem('from-page', 'x'), () => { document.cookie = 'from-page=x' }, () => indexedDB.open('from-page'), () => caches.open('from-page'), () => new BroadcastChannel('from-page').postMessage('x'), () => navigator.storage.getDirectory(), () => navigator.serviceWorker.register('/sw.js')]; for (const t of tries) { try { Promise.resolve(t()).catch(() => {}) } catch (e) {} } say('tried')`
    await openInApp(page, pageOf(writes, currentSinks()))
    await page.waitForTimeout(1_500)
    const inApp = await page.evaluate(async () => ({
      local: window.localStorage.getItem('from-page'),
      session: window.sessionStorage.getItem('from-page'),
      cookie: document.cookie.includes('from-page'),
      databases: (await indexedDB.databases()).some((one) => one.name === 'from-page'),
      caches: (await caches.keys()).includes('from-page'),
    }))
    expect(inApp).toEqual({ local: null, session: null, cookie: false, databases: false, caches: false })
  })
})

test.describe('a page that is drawn', () => {
  const FIRST = `<!doctype html><html><head><title>t</title><style>#box { background: rgb(1, 2, 3); color: #fff }</style></head><body><div id="box">before</div><script>document.getElementById('box').textContent = 'script ran'</script></body></html>`

  test('runs its own scripts and styles inside its frame, which the app names with the author and holds to the sandbox and nothing more', async ({ page }) => {
    await openInApp(page, FIRST)
    const relay = page.locator(FRAME)
    await expect(relay).toHaveAttribute('sandbox', 'allow-scripts')
    await expect(relay).toHaveAttribute('src', '/frame/page.html')
    await expect(relay).toHaveAttribute('referrerpolicy', 'no-referrer')
    for (const name of ['allow', 'allowfullscreen', 'credentialless', 'csp', 'srcdoc']) expect(await relay.getAttribute(name), `${name} of the relay's frame`).toBeNull()
    const nested = page.frameLocator(FRAME).frameLocator('iframe')
    await expect(nested.locator('#box')).toHaveText('script ran')
    await expect(nested.locator('#box')).toHaveCSS('background-color', 'rgb(1, 2, 3)')
    const inner = await page.locator(FRAME).evaluate((frame) => (frame as HTMLIFrameElement).contentDocument === null)
    expect(inner, 'the app cannot read the relay').toBe(true)
  })

  test('puts the page in a frame of the relay that has the sandbox and its own policy, whatever the relay’s headers say', async ({ page }) => {
    await openInApp(page, FIRST)
    const frame = page.frameLocator(FRAME).locator('iframe')
    await expect(frame).toHaveAttribute('sandbox', 'allow-scripts')
    await expect(frame).toHaveAttribute('referrerpolicy', 'no-referrer')
    for (const name of ['allow', 'allowfullscreen', 'credentialless', 'csp']) expect(await frame.getAttribute(name), `${name} of the page's frame`).toBeNull()
    const policy = page.frameLocator(FRAME).frameLocator('iframe').locator('head > meta[http-equiv="Content-Security-Policy"]')
    await expect(policy).toHaveCount(1)
    expect(await policy.getAttribute('content')).toBe(
      "default-src 'none'; script-src 'unsafe-inline' 'unsafe-eval'; style-src 'unsafe-inline'; font-src data:; img-src data: blob:; media-src data: blob:; connect-src 'none'; form-action 'none'; base-uri 'none'",
    )
  })

  test('is served by a relay that has a policy of its own and carries no token, while the app’s page keeps its own', async ({ page }) => {
    const relay = await page.request.get('/frame/page.html')
    expect(relay.headers()['content-security-policy']).toBe(
      "default-src 'none'; script-src 'self' 'unsafe-inline' 'unsafe-eval'; style-src 'unsafe-inline'; img-src data: blob:; media-src data: blob:; font-src data:; connect-src 'none'; form-action 'none'; base-uri 'none'; frame-ancestors 'self'; sandbox allow-scripts",
    )
    expect(relay.headers()['permissions-policy']).toContain('clipboard-write=()')
    expect(relay.headers()['permissions-policy']).toContain('camera=()')
    expect(relay.headers()['x-content-type-options']).toBe('nosniff')
    expect(await relay.text()).not.toContain('agency-token')
    const app = await page.request.get('/desk')
    expect(app.headers()['content-security-policy']).toContain("style-src 'self'; img-src 'self' data:")
    expect(app.headers()['content-security-policy']).not.toContain('unsafe')
  })

  test('is given the libraries it names through the node and nothing from the public hosts, and only those of the list', async ({ page }) => {
    const asked: string[] = []
    page.on('request', (request) => asked.push(request.url()))
    const html = `<!doctype html><html><head><link rel="stylesheet" href="https://cdnjs.cloudflare.com/ajax/libs/acme-style/2.0.0/style.min.css"><script src="https://cdn.jsdelivr.net/npm/acme-counter@1.2.3/dist/counter.min.js"></script><script src="https://cdn.jsdelivr.net/npm/acme-counter@^1.2.3/dist/counter.min.js"></script><script src="https://evil.example/x.js"></script><script src="https://cdn.jsdelivr.net/npm/acme-broken@1.0.0/dist/broken.js"></script></head><body><p id="note" class="acme-note">note</p><p id="out">none</p><script>document.getElementById('out').textContent = typeof AcmeCounter + ' ' + (window.AcmeCounter ? AcmeCounter.total() : '-') + ' ' + typeof AcmeBroken</script></body></html>`
    await openInApp(page, html)
    const nested = page.frameLocator(FRAME).frameLocator('iframe')
    await expect(nested.locator('#out')).toHaveText('object 42 undefined')
    await expect(nested.locator('#note')).toHaveCSS('color', 'rgb(1, 2, 3)')
    const libraryAsks = asked.filter((url) => url.includes('/api/page-libs')).map((url) => new URL(url).searchParams.get('url'))
    expect(libraryAsks.sort()).toEqual(['https://cdn.jsdelivr.net/npm/acme-broken@1.0.0/dist/broken.js', 'https://cdn.jsdelivr.net/npm/acme-counter@1.2.3/dist/counter.min.js', 'https://cdnjs.cloudflare.com/ajax/libs/acme-style/2.0.0/style.min.css'])
    expect(asked.filter((url) => !url.startsWith(`http://127.0.0.1:${process.env.AGENCY_E2E_PORT ?? '4173'}/`)), 'requests that left the node').toEqual([])
  })

  test('fills the pane below the header and its band to the foot of the screen, with a scroll of its own, set by the screen and not by the page', async ({ page }) => {
    await openInApp(page, `<!doctype html><body><div style="height:4000px">tall</div>`)
    const screenHeight = page.viewportSize()?.height ?? 0
    const frame = (await page.locator(FRAME).boundingBox())!
    const band = (await page.getByText('Not the app’s screen').boundingBox())!
    expect(frame.y + frame.height).toBeCloseTo(screenHeight, 0)
    expect(frame.y).toBeGreaterThan(band.y)
    expect(frame.height).toBeGreaterThan(screenHeight / 2)
  })
})

test.describe('a page that hangs, floods or leaves', () => {
  test('R13: a loop of the page’s own code is stopped within 3 s, and the page goes on answering past the time after which a silent one is taken away', async ({ page }) => {
    // Each kind of loop the relay steps, one after the other, each in a task of its own: each is stopped, says how long it ran, and the page then answers again.
    // The last two: a loop that catches the stop of the loop inside it is stopped at its own next step (its `turns` is 1); and a loop whose turns grow slow after many quick ones (each slow turn waits
    // 30 ms in a loop over items, which is not stepped) is still stopped within a slow turn or two of its budget, since the clock is read again at once when the steps come slowly.
    const slowTurn = 'var until = performance.now() + 30; for (var item of { [Symbol.iterator]: function () { return { next: function () { return { done: performance.now() >= until } } } } }) {}'
    const loops = ['while (true) {}', 'for (;;) {}', 'do {} while (true)', 'for (var i = 0; i >= 0; i++) {}', 'while (true) { turns++; try { for (;;) {} } catch (e) {} }', `for (var j = 0; ; j++) { if (j > 100000) { ${slowTurn} } }`]
    const steps = loops.map((loop, index) => `function loop${index}() { var started = performance.now(); var turns = 0; try { ${loop} } catch (e) { say('${index} ' + (e instanceof RangeError) + ' ' + Math.round(performance.now() - started) + ' ' + turns) } }`).join('\n')
    const chain = `${steps}\nvar order = [${loops.map((_, index) => `loop${index}`).join(', ')}]; function next(index) { if (index < order.length) setTimeout(function () { order[index](); next(index + 1) }, 1500) } next(0)`
    await openInApp(page, `<!doctype html><body><p id="alive">alive</p><div id="said"></div><script>function say(words) { var line = document.createElement('p'); line.textContent = words; document.getElementById('said').appendChild(line) }\n${chain}</script>`)
    const nested = page.frameLocator(FRAME).frameLocator('iframe')
    await expect(nested.locator('#said p')).toHaveCount(loops.length, { timeout: 40_000 })
    const said = await nested.locator('#said p').allTextContents()
    for (const [index, line] of said.entries()) {
      const [at, isRange, ms, turns] = line.split(' ')
      expect(turns, `${loops[index]}: the turns of a loop that catches the stop inside it`).toBe(index === 4 ? '1' : '0')
      expect(at, line).toBe(String(index))
      expect(isRange, `${loops[index]} was stopped by the step`).toBe('true')
      expect(Number(ms), `${loops[index]} ran for its budget and not much more`).toBeGreaterThanOrEqual(3_000)
      expect(Number(ms), `${loops[index]} ran for its budget and not much more`).toBeLessThan(3_500)
    }
    await expect(page.locator(FRAME), 'the page answered, so it was kept').toBeVisible()
    await expect(nested.locator('#alive')).toHaveText('alive')
  })

  test('R13: a loop that never ends and that the relay never saw freezes only its frame: the app answers, and the words stand in its place', async ({ page }) => {
    // Code the page makes at run time is not stepped: the app's watch of the beat ends it.
    await openInApp(page, `<!doctype html><body><p>before</p><script>setTimeout(function () { eval('while (true) {}') }, 500)</script>`)
    // The app's own thread answers a round trip each time it is asked, while the page's loop runs.
    for (let press = 0; press < 4; press += 1) {
      const started = Date.now()
      await page.evaluate(() => new Promise<void>((done) => setTimeout(done, 20)))
      expect(Date.now() - started, 'the app answers while the page spins').toBeLessThan(3_000)
      await page.waitForTimeout(400)
    }
    await expect(page.getByText('The page stopped answering and was closed. What it says:')).toBeVisible({ timeout: 15_000 })
    await expect(page.getByText('The page says: choose the first.')).toBeVisible()
    await expect(page.locator(FRAME)).toHaveCount(0)
    await expect(page.getByRole('button', { name: /^(Load it again|You can load it again in \d+ s)$/ })).toBeDisabled()
  })

  test('a page that answers is kept, past the time after which a silent one is taken away', async ({ page }) => {
    await openInApp(page, `<!doctype html><body><p id="alive">alive</p>`)
    // The app takes a page away after 5 s without a beat; the beats come each second for as long as the page answers.
    await page.waitForTimeout(7_500)
    await expect(page.locator(FRAME)).toBeVisible()
    await expect(page.frameLocator(FRAME).frameLocator('iframe').locator('#alive')).toHaveText('alive')
  })

  test('R13: a flood of messages to the app and to the relay changes nothing, and the page goes on', async ({ page }) => {
    await recordMessages(page)
    await openInApp(page, `<!doctype html><body><p id="alive">alive</p><script>setInterval(function () { for (var i = 0; i < 1000; i++) { parent.postMessage({ proposal: 'a' }, '*'); top.postMessage({ proposal: 'a' }, '*') } }, 10)</script>`)
    await page.waitForTimeout(3_000)
    await expect(page.locator(FRAME)).toBeVisible()
    await expect(page.frameLocator(FRAME).frameLocator('iframe').locator('#alive')).toHaveText('alive')
    const messages = await messagesOf(page)
    expect(messages.words.filter((one) => one.isRelay).every((one) => one.data.startsWith('agency-page-'))).toBe(true)
    expect(new URL(page.url()).pathname).toBe('/desk')
  })

  test('a page that moves its frame by itself is taken away and the words stand in its place', async ({ page }) => {
    await openInApp(page, `<!doctype html><body><p>before</p><script>setTimeout(function () { location.reload() }, 600)</script>`)
    await expect(page.getByText('The page tried to move its frame and was closed. What it says:')).toBeVisible({ timeout: 15_000 })
    await expect(page.locator(FRAME)).toHaveCount(0)
  })
})
