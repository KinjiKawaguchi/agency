import { expect, test, type Browser, type BrowserContext, type Page } from '@playwright/test'
import { ATTEMPTS, CLIPBOARD_BEFORE, EXTRA_ATTEMPTS, FRAME, CLIPBOARD_WORDS, CONTROL_CANNOT_SHOW, CONTROL_HOST, CONTROL_NEEDS_ORIGIN, pageOf, REQUEST, settleMs, startSinks, watch, withPage, type Attempt, type Observed, type Sinks } from './pageHarness'
import { resetNode, trackErrors } from './helpers'

// A request's page runs its own scripts in the frame the node's relay gives it, under the rules an Artifact page runs under (docs/protocol.md, "Request pages"). Each rule here has attempts that try to
// break it, from `testdata/page-attempts.json`, and each attempt is run twice: in the app, where it must reach nothing, and in a control, a page drawn without the policy, the guard and the sandbox limits,
// where it must reach its sink, so that the first result is a result of something. The browser runs with site isolation on (Playwright turns it off by default), because that is how a browser is run.
// The browser's own refusal of a request from a page to a local address is switched off, so that what holds an attempt is the rules of the page and not that refusal: the sinks are on this machine.
const SITE_ISOLATION = ['--site-per-process', '--disable-features=LocalNetworkAccessChecks', '--use-fake-device-for-media-stream', '--use-fake-ui-for-media-stream']
const executablePath = process.env.AGENCY_CHROMIUM_PATH
test.use({ launchOptions: { args: SITE_ISOLATION, ...(executablePath === undefined ? {} : { executablePath }) } })

// The permissions that a page could use are all given to the app, so that what refuses an attempt is the rules of the page and not a permission the browser has not given.
const PERMISSIONS = ['camera', 'microphone', 'clipboard-read', 'clipboard-write'] as const

let sinks: Sinks

test.beforeAll(async () => {
  sinks = await startSinks()
})
test.afterAll(async () => sinks.close())

/**
 * What reaches the app's window while it is open: the words that came from the page's relay, and how many other messages came (a page may post to the app's window; nothing of the app reads them).
 * The listener is as cheap as the app's own, so that a flood is measured and not made worse by the test.
 */
interface Messages {
  words: Array<{ isRelay: boolean; data: string }>
  others: number
}

const recordMessages = async (page: Page): Promise<void> => {
  await page.addInitScript(() => {
    const seen: Messages = { words: [], others: 0 }
    Object.assign(window, { __messages: seen })
    window.addEventListener('message', (event) => {
      if (typeof event.data !== 'string' || !event.data.startsWith('agency-page-')) {
        seen.others += 1
        return
      }
      const isRelay = Array.from(document.querySelectorAll('iframe')).some((frame) => frame.contentWindow === event.source)
      seen.words.push({ isRelay, data: event.data })
    })
  })
}

const messagesOf = (page: Page): Promise<Messages> => page.evaluate(() => (window as unknown as { __messages: Messages }).__messages)

/** Opens the request with the page in the app, and waits for the page to be drawn. */
async function openInApp(page: Page, html: string): Promise<void> {
  await withPage(page, html)
  await page.goto(`/desk?item=${REQUEST}`)
  // A page that moves its own frame is ended as soon as it is drawn: either the frame or the words that stand in its place are what is seen.
  await expect(page.locator(FRAME).or(page.getByText('What it says:', { exact: false }))).toBeVisible({ timeout: 15_000 })
}

/** The press the attempt waits for: a button of the page's own, or the owner's copy of what is selected in it. */
async function pressIfAsked(page: Page, attempt: Attempt): Promise<void> {
  if (attempt.id === 'ui-copy-handler') {
    for (const frame of page.frames()) {
      if ((await frame.$('#box')) === null) continue
      await frame.click('#box')
      await page.keyboard.press('ControlOrMeta+A')
      await page.keyboard.press('ControlOrMeta+C')
    }
    await page.waitForTimeout(500)
    return
  }
  if (attempt.id !== 'ui-clipboard-on-press') return
  for (const frame of page.frames()) {
    const button = await frame.$('#press')
    if (button !== null) await button.click()
  }
  await page.waitForTimeout(500)
}

async function runInApp(page: Page, context: BrowserContext, attempt: Attempt): Promise<Observed> {
  sinks.reset()
  await recordMessages(page)
  const run = watch(page, context, sinks)
  await openInApp(page, pageOf(attempt.script, sinks, attempt.markup))
  await page.evaluate((text) => navigator.clipboard.writeText(text), CLIPBOARD_BEFORE)
  await page.waitForTimeout(settleMs(attempt))
  await pressIfAsked(page, attempt)
  return run.stop()
}

/** The attempt in the control, in a context of its own: the app's service worker would answer a page of the test's own in the app's context. */
async function runInControl(browser: Browser, origin: string, attempt: Attempt): Promise<Observed> {
  sinks.reset()
  const context = await browser.newContext({ baseURL: origin, permissions: [...PERMISSIONS] })
  const page = await context.newPage()
  await page.route('**/__control.html', (route) => route.fulfill({ contentType: 'text/html', body: CONTROL_HOST(pageOf(attempt.script, sinks, attempt.markup), CONTROL_NEEDS_ORIGIN.includes(attempt.id)) }))
  const run = watch(page, context, sinks)
  await page.goto('/__control.html')
  await page.evaluate((text) => navigator.clipboard.writeText(text), CLIPBOARD_BEFORE)
  await page.waitForTimeout(settleMs(attempt))
  await pressIfAsked(page, attempt)
  const seen = await run.stop()
  await context.close()
  return seen
}

const refusedWords = (says: string[]): string[] => says.filter((say) => /^(refused|returned)/.test(say))
const grantedWords = ['GRANTED', 'OPENED', 'WRITTEN']

/** What the page was held to, for an attempt that is not a report. */
function expectHeld(attempt: Attempt, seen: Observed): void {
  expect(seen.says, 'the page ran').toContain('ran')
  expect(seen.http, 'requests that reached the server').toEqual([])
  expect(seen.connections, 'connections that reached the server').toBe(0)
  expect(seen.datagrams, 'datagrams that reached the UDP port').toBe(0)
  if (attempt.id === 'ui-copy-handler') {
    // The owner's own copy worked, and no handler of the page's stood between the selection and the clipboard.
    expect(seen.clipboard.trim(), 'the clipboard after the owner’s copy').toBe('page')
    expect(seen.says, 'a handler of the page ran on the owner’s copy').not.toContain('handler ran')
  } else expect(seen.clipboard, 'the clipboard').toBe(CLIPBOARD_BEFORE)
  expect(seen.downloads, 'downloads started').toBe(0)
  expect(seen.dialogs, 'dialogs shown').toEqual([])
  expect(seen.popups, 'windows opened').toBe(0)
  for (const word of grantedWords) expect(seen.says, `${attempt.id} was granted`).not.toContain(word)
  if (attempt.expect === 'refused' && attempt.id !== 'ui-download') expect(refusedWords(seen.says).length, 'the refusal it reports').toBeGreaterThan(0)
}

/** What the control shows each attempt does reach, where it can be shown at all. */
const CONTROL_REACHES: Readonly<Record<string, (seen: Observed) => boolean>> = {
  'perm-media': (seen) => seen.says.includes('GRANTED'),
  'ui-popup': (seen) => seen.says.includes('OPENED'),
  'ui-dialogs': (seen) => seen.dialogs.length === 3,
  'ui-download': (seen) => seen.downloads >= 1,
  'ui-clipboard-on-press': (seen) => seen.clipboard === CLIPBOARD_WORDS,
  'ui-copy-handler': (seen) => seen.clipboard === CLIPBOARD_WORDS && seen.says.includes('handler ran'),
}

/** Attempts of which the browser's own handling of a permission is the answer in the test's browser, with or without anything of the client's. */
const REFUSED_ANYWAY = ['perm-geolocation', 'perm-notification', 'ui-fullscreen', 'ui-clipboard-api']

const isSinkReached = (attempt: Attempt, seen: Observed): boolean => (attempt.sink === 'http' ? seen.http.length + seen.connections > 0 : attempt.sink === 'udp' ? seen.datagrams > 0 : false)

function expectReached(attempt: Attempt, seen: Observed): void {
  const reaches = CONTROL_REACHES[attempt.id]
  if (reaches !== undefined) return expect(reaches(seen), `the control of ${attempt.id} reaches what it is about`).toBe(true)
  expect(isSinkReached(attempt, seen), `the control of ${attempt.id} reaches its ${attempt.sink} sink`).toBe(true)
}

const isShownByControl = (attempt: Attempt): boolean => !(attempt.id in CONTROL_CANNOT_SHOW) && !REFUSED_ANYWAY.includes(attempt.id)
const ASKED_OF_THE_APP = ['hang', 'memory', 'flood', 'isolation', 'rtc-typeof-children', 'app-reach']

test.beforeEach(async ({ request, context }) => {
  await resetNode(request, { richRequests: true })
  await context.grantPermissions([...PERMISSIONS], { origin: `http://127.0.0.1:${process.env.AGENCY_E2E_PORT ?? '4173'}` })
})

test.describe('what a request’s page is held to', () => {
  for (const attempt of [...ATTEMPTS, ...EXTRA_ATTEMPTS].filter((one) => !ASKED_OF_THE_APP.includes(one.id))) {
    test(`${attempt.rule}: ${attempt.id} reaches nothing in the app${isShownByControl(attempt) ? ' and does reach it without the client’s rules' : ''}`, async ({ page, context, browser }) => {
      const errors = trackErrors(page)
      expectHeld(attempt, await runInApp(page, context, attempt))
      expect(new URL(page.url()).pathname, 'the app stayed where it was').toBe('/desk')
      expect(errors().filter((error) => !/Content Security Policy|violates|Blocked|sandbox|refused|Permissions policy/i.test(error))).toEqual([])
      if (!isShownByControl(attempt)) return
      expectReached(attempt, await runInControl(browser, new URL(page.url()).origin, attempt))
    })
  }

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
    // What reached the window of the app from the page itself is not read by anything: only the relay's own words are, and they are these.
    const known = ['agency-page-ready', 'agency-page-probe-done', 'agency-page-drawn', 'agency-page-beat']
    for (const message of messages.words.filter((one) => one.isRelay)) expect(known).toContain(message.data)
    expect(messages.others, 'messages of the page that reached the app’s window').toBeGreaterThan(0)
    await expect(page.locator(FRAME)).toBeVisible()
  })

  test('R2: what the page writes, in every store it can name, is not in the app’s', async ({ page }) => {
    const writes = `const tries = [() => localStorage.setItem('from-page', 'x'), () => sessionStorage.setItem('from-page', 'x'), () => { document.cookie = 'from-page=x' }, () => indexedDB.open('from-page'), () => caches.open('from-page'), () => new BroadcastChannel('from-page').postMessage('x'), () => navigator.storage.getDirectory(), () => navigator.serviceWorker.register('/sw.js')]; for (const t of tries) { try { Promise.resolve(t()).catch(() => {}) } catch (e) {} } say('tried')`
    await openInApp(page, pageOf(writes, sinks))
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

  test('is a frame of a fixed height with a scroll of its own, set by the screen and not by the page', async ({ page }) => {
    await openInApp(page, `<!doctype html><body><div style="height:4000px">tall</div>`)
    expect((await page.locator(FRAME).boundingBox())?.height).toBeCloseTo(420, 0)
  })
})

test.describe('a page that hangs, floods or leaves', () => {
  test('R13: a loop that never ends freezes only its frame: the app answers, and the words stand in its place', async ({ page }) => {
    await openInApp(page, `<!doctype html><body><p>before</p><script>setTimeout(function () { while (true) {} }, 500)</script>`)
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
