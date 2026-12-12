import { expect, test } from '@playwright/test'
import { FRAME, REQUEST, startSinks, watch, withPage, type Sinks } from './pageHarness'
import { resetNode } from './helpers'

// Where the browser runs the app and the relay's frame on one thread (site isolation off, which Playwright's own launch does and some browsers do), a page that hangs would freeze the app. The app asks the
// relay's thread before it sends the page, finds it is its own, and sends the page with its scripts off: the page's markup and styles are drawn, and nothing of it runs (docs/protocol.md, "Request pages").
const executablePath = process.env.AGENCY_CHROMIUM_PATH
test.use({ launchOptions: { args: ['--disable-site-isolation-trials', '--disable-features=IsolateOrigins,site-per-process,LocalNetworkAccessChecks'], ...(executablePath === undefined ? {} : { executablePath }) } })

let sinks: Sinks
test.beforeAll(async () => {
  sinks = await startSinks()
})
test.afterAll(async () => sinks.close())
// The node that lists a request's page is the one this spec asks for, whichever spec ran before it.
test.beforeEach(async ({ request }) => resetNode(request, { richRequests: true }))

/** A page with markup, a style, a handler and scripts that would reach the network; `say` reports to the test, as the harness's pages do. */
const markupWith = (sinkOrigin: string): string =>
  `<!doctype html><html><head><style>#shown { color: rgb(1, 2, 3) }</style></head><body><script>window.say = function (text) { console.log('SAY ' + text) }</script><p id="shown">still drawn</p><button onclick="say('clicked')">press</button><script>say('ran'); fetch('${sinkOrigin}/shared')</script></body></html>`

test.describe('where the relay shares the app’s thread', () => {
  test('the page is drawn with its scripts off: its markup and styles show and nothing of it runs', async ({ page, context }) => {
    sinks.reset()
    const run = watch(page, context, sinks)
    await withPage(page, markupWith(sinks.httpOrigin))
    await page.goto(`/desk?item=${REQUEST}`)
    await expect(page.locator(FRAME)).toBeVisible({ timeout: 15_000 })
    const shown = page.frameLocator(FRAME).frameLocator('iframe').locator('#shown')
    await expect(shown).toHaveText('still drawn')
    await expect(shown).toHaveCSS('color', 'rgb(1, 2, 3)')
    await page.frameLocator(FRAME).frameLocator('iframe').getByRole('button').click()
    await page.waitForTimeout(1_000)
    const seen = await run.stop()
    expect(seen.says).toEqual([])
    expect(seen.http).toEqual([])
    const nested = page.frames().find((frame) => frame.url() === 'about:srcdoc')
    expect(await (await nested?.frameElement())?.getAttribute('sandbox')).toBe('')
  })

  test('a page that never ends cannot freeze the app, because it never runs', async ({ page }) => {
    await withPage(page, '<!doctype html><body><p id="shown">before the loop</p><script>while (true) {}</script>')
    await page.goto(`/desk?item=${REQUEST}`)
    await expect(page.locator(FRAME)).toBeVisible({ timeout: 15_000 })
    await expect(page.frameLocator(FRAME).frameLocator('iframe').locator('#shown')).toHaveText('before the loop')
    for (let round = 0; round < 3; round += 1) {
      const started = Date.now()
      await page.evaluate(() => new Promise<void>((done) => setTimeout(done, 20)))
      expect(Date.now() - started, 'the app answers').toBeLessThan(3_000)
      await page.waitForTimeout(500)
    }
    await expect(page.getByText('The page stopped answering and was closed. What it says:')).toHaveCount(0)
  })
})
