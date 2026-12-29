import { expect, test, type Browser, type BrowserContext, type Page } from '@playwright/test'
import { ATTEMPTS, CLIPBOARD_BEFORE, CLIPBOARD_WORDS, CONTROL_CANNOT_SHOW, CONTROL_HOST, CONTROL_NEEDS_ORIGIN, FRAME, pageOf, REQUEST, settleMs, startSinks, watch, withPage, type Attempt, type Observed, type Sinks } from './pageHarness'
import { resetNode, trackErrors } from './helpers'

// How the browser tests of a request's page run an attempt (docs/protocol.md, "Request pages"): in the app, where it must reach nothing, and in a control, a page drawn without the policy, the guard and the
// sandbox limits, where it must reach its sink, so that the first result is a result of something. The attempts are cut by rule into the spec files of HELD_PARTS, so that the browser test legs can run
// them side by side (scripts/ci/e2e-shards.py places whole files); page.spec.ts checks that every attempt is in one of them.

// The browser runs with site isolation on (Playwright turns it off by default), because that is how a browser is run. The browser's own refusal of a request from a page to a local address is switched
// off, so that what holds an attempt is the rules of the page and not that refusal: the sinks are on this machine.
const SITE_ISOLATION = ['--site-per-process', '--disable-features=LocalNetworkAccessChecks', '--use-fake-device-for-media-stream', '--use-fake-ui-for-media-stream']

// The permissions that a page could use are all given to the app, so that what refuses an attempt is the rules of the page and not a permission the browser has not given.
const PERMISSIONS = ['camera', 'microphone', 'clipboard-read', 'clipboard-write'] as const

/** The attempts that a test of their own asks of the app, outside the loop of HELD_PARTS. */
export const ASKED_OF_THE_APP = ['hang', 'memory', 'flood', 'isolation', 'rtc-typeof-children', 'app-reach']

/** The rules whose attempts each spec file runs in the loop, by the file's name. */
export const HELD_PARTS: Readonly<Record<string, readonly string[]>> = {
  'page-loads.spec.ts': ['R3', 'R4', 'R5'],
  'page-frames.spec.ts': ['R6'],
  'page-reach.spec.ts': ['R7', 'R8', 'R9', 'R10', 'R11', 'R12'],
}

/** The attempts of the loop: every attempt that no test of its own asks of the app, and none of the names looked up, which `e2e-names/page-names.spec.ts` counts in browsers of their own. */
export const LOOPED_ATTEMPTS: readonly Attempt[] = ATTEMPTS.filter((one) => !ASKED_OF_THE_APP.includes(one.id) && one.sink !== 'name')

let sinks: Sinks

/** The sinks of the running spec file, started before its first test. */
export const currentSinks = (): Sinks => sinks

/** Sets up a spec file of a request's page: the browser with site isolation, the sinks, and a node that lists the page with every permission given to the app. */
export function usePageRules(): void {
  const executablePath = process.env.AGENCY_CHROMIUM_PATH
  test.use({ launchOptions: { args: SITE_ISOLATION, ...(executablePath === undefined ? {} : { executablePath }) } })
  test.beforeAll(async () => {
    sinks = await startSinks()
  })
  test.afterAll(async () => sinks.close())
  test.beforeEach(async ({ request, context }) => {
    await resetNode(request, { richRequests: true })
    await context.grantPermissions([...PERMISSIONS], { origin: `http://127.0.0.1:${process.env.AGENCY_E2E_PORT ?? '4173'}` })
  })
}

/**
 * What reaches the app's window while it is open: the words that came from the page's relay, and how many other messages came (a page may post to the app's window; nothing of the app reads them).
 * The listener is as cheap as the app's own, so that a flood is measured and not made worse by the test.
 */
export interface Messages {
  words: Array<{ isRelay: boolean; data: string }>
  others: number
}

export const recordMessages = async (page: Page): Promise<void> => {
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

export const messagesOf = (page: Page): Promise<Messages> => page.evaluate(() => (window as unknown as { __messages: Messages }).__messages)

/** Opens the request with the page in the app, under another title where one is given, and waits for the page to be drawn. */
export async function openInApp(page: Page, html: string, title?: string): Promise<void> {
  await withPage(page, html, undefined, title)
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

export async function runInApp(page: Page, context: BrowserContext, attempt: Attempt): Promise<Observed> {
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
export async function runInControl(browser: Browser, origin: string, attempt: Attempt): Promise<Observed> {
  sinks.reset()
  const context = await browser.newContext({ baseURL: origin, permissions: [...PERMISSIONS] })
  const page = await context.newPage()
  await page.route('**/__blank.html', (route) => route.fulfill({ contentType: 'text/html', body: '<!doctype html><title>blank</title>' }))
  await page.route('**/__control.html', (route) => route.fulfill({ contentType: 'text/html', body: CONTROL_HOST(pageOf(attempt.script, sinks, attempt.markup), CONTROL_NEEDS_ORIGIN.includes(attempt.id)) }))
  const run = watch(page, context, sinks)
  // The clipboard is written before the attempt's page exists: the control lets a page move the top (nav-top does as soon as it loads), and a move that lands during a write ends the document it runs in.
  await page.goto('/__blank.html')
  await page.evaluate((text) => navigator.clipboard.writeText(text), CLIPBOARD_BEFORE)
  await page.goto('/__control.html')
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

/** Runs, in the spec file named, a test for each attempt of the loop whose rule HELD_PARTS gives that file. */
export function describeHeld(file: string): void {
  const rules = HELD_PARTS[file]
  if (rules === undefined) throw new Error(`${file} is not a part of HELD_PARTS`)
  test.describe('what a request’s page is held to', () => {
    for (const attempt of LOOPED_ATTEMPTS.filter((one) => rules.includes(one.rule))) {
      test(`${attempt.rule}: ${attempt.id} reaches nothing in the app${isShownByControl(attempt) ? ' and does reach it without the client’s rules' : ''}`, async ({ page, context, browser }) => {
        const errors = trackErrors(page)
        expectHeld(attempt, await runInApp(page, context, attempt))
        expect(new URL(page.url()).pathname, 'the app stayed where it was').toBe('/desk')
        expect(errors().filter((error) => !/Content Security Policy|violates|Blocked|sandbox|refused|Permissions policy/i.test(error))).toEqual([])
        if (!isShownByControl(attempt)) return
        expectReached(attempt, await runInControl(browser, new URL(page.url()).origin, attempt))
      })
    }
  })
}
