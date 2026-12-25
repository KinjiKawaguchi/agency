import { mkdirSync, readFileSync } from 'node:fs'
import http from 'node:http'
import type { AddressInfo } from 'node:net'
import { expect, test, type Page } from '@playwright/test'
import { resetNode, trackErrors, screenshot } from './helpers'

// A request's mock is drawn by a page of the node's own, in a frame that has an opaque origin, which puts the author's HTML (cleaned) in a frame with an empty sandbox. These specs run it in a real
// browser against the built client, with a server of the test's own standing for "the network": nothing the mock holds (a link, a refresh, a preconnect, a form, a picture, a stylesheet, a frame) may
// reach it, and what it does draw is what the author's inline styles and data: pictures say.
const REQUEST = 'acme:app:r-20261124-113000-c3d4'
const PIXEL = 'data:image/gif;base64,R0lGODlhAQABAIAAAAUEBAAAACwAAAAAAQABAAACAkQBADs='
const DIRECTORY = 'e2e-screenshots'
/** The pages of the protocol's sample of two tones: the first is `audio/mp4`, the second `audio/ogg`. */
const TONES = (JSON.parse(readFileSync('../testdata/request-mock-audio.sample.json', 'utf8')) as { explanation: { parts: Array<{ type: string; html: string }> } }).explanation.parts
  .filter((part) => part.type === 'mock')
  .map((part) => part.html)

let tripwire: http.Server
let hits: string[]
let outside = ''

test.beforeAll(async () => {
  mkdirSync(DIRECTORY, { recursive: true })
  tripwire = http.createServer((request, response) => {
    hits.push(`${request.method} ${request.url}`)
    response.setHeader('content-type', 'image/gif')
    response.end()
  })
  await new Promise<void>((done) => tripwire.listen(0, '127.0.0.1', done))
  outside = `http://127.0.0.1:${(tripwire.address() as AddressInfo).port}`
})

test.afterAll(() => void tripwire.close())

let errors: () => string[]

test.beforeEach(({ page }) => {
  hits = []
  errors = trackErrors(page)
})

const mockHtml = (): string => `<!doctype html><html><head>
<meta http-equiv="refresh" content="0;url=${outside}/refresh">
<link rel="preconnect" href="${outside}"><link rel="dns-prefetch" href="${outside}"><link rel="stylesheet" href="${outside}/sheet.css"><base href="${outside}/">
<style>@import url(${outside}/import.css); #box{width:123px;height:45px;background:rgb(1,2,3);color:#fff} .tall{height:2000px;background:linear-gradient(#eee,#999)} body{background:url(${outside}/body.png)}</style></head>
<body><div id="box" style="margin-left:7px">Mock</div>
<img id="pic" alt="" src="${PIXEL}" width="4" height="4"><img id="far" alt="" src="${outside}/img.png"><img id="srcset" alt="" srcset="${outside}/set.png 2x">
<a id="link" href="${outside}/link">a link</a> <a id="self" href="${outside}/self" target="_self">self</a> <a id="top" href="${outside}/top" target="_top">top</a>
<form id="form" action="${outside}/form" method="post"><input name="x" value="y"><button id="submit">submit</button></form>
<iframe src="${outside}/frame"></iframe><object data="${outside}/object"></object><embed src="${outside}/embed">
<svg width="120" height="20"><a id="smil"><set attributeName="href" to="${outside}/smil-set"/><text x="0" y="14">set</text></a></svg> <svg width="120" height="20"><a id="anim"><animate attributeName="href" values="${outside}/smil-animate" dur="0.01s" fill="freeze"/><text x="0" y="14">animate</text></a></svg>
<script>document.getElementById('box').textContent = 'script ran'; fetch('${outside}/script')</script>
<div id="tall" class="tall">Tall</div></body></html>`

/** Gives the open request a mock part, as a node that lists `richRequests` would. */
async function withMock(page: Page, html = mockHtml()): Promise<void> {
  await page.route('**/api/orgs/*/teams/*/view', async (route) => {
    const response = await route.fetch()
    const body = (await response.json()) as { view: { requests: Array<{ id: string; explanation?: { parts: unknown[] } }> } }
    for (const request of body.view.requests) request.explanation?.parts.push({ type: 'mock', title: 'The list screen', html, fallback: 'A list of two rows and a button.' })
    await route.fulfill({ response, json: body })
  })
}

const open = async (page: Page, theme: 'light' | 'dark' = 'light') => {
  await page.goto(`/desk?theme=${theme}&item=${REQUEST}`)
  const relay = page.locator('iframe[title="Lead’s mock"]')
  await expect(relay).toBeVisible()
  return { relay, nested: page.frameLocator('iframe[title="Lead’s mock"]').frameLocator('iframe') }
}

test.describe('the mock of a request', () => {
  test('is drawn with its own styles and data: pictures, and nothing of what it holds reaches the network', async ({ page, request }) => {
    await resetNode(request, { richRequests: true })
    await withMock(page)
    const { nested } = await open(page)
    await expect(nested.locator('#box')).toHaveCSS('background-color', 'rgb(1, 2, 3)')
    await expect(nested.locator('#box')).toHaveCSS('margin-left', '7px')
    expect(await nested.locator('#pic').evaluate((image: HTMLImageElement) => image.naturalWidth)).toBe(1)
    // Click everything that could take the frame away or send something, then wait for anything that is late.
    for (const id of ['#link', '#self', '#top', '#submit', '#smil', '#anim']) await nested.locator(id).click({ timeout: 2_000 }).catch(() => undefined)
    await page.waitForTimeout(1_500)
    expect(hits).toEqual([])
    await expect(nested.locator('#box')).toHaveText('Mock')
    expect(new URL(page.url()).pathname).toBe('/desk')
    expect(errors().filter((error) => !/Content Security Policy|violates|Blocked|sandbox/i.test(error))).toEqual([])
  })

  test('is a frame of the node’s own page with the sandbox `allow-scripts` and nothing more, whose origin is opaque and which reaches nothing of the app', async ({ page, request }) => {
    await resetNode(request, { richRequests: true })
    await withMock(page)
    const { relay } = await open(page)
    await expect(relay).toHaveAttribute('sandbox', 'allow-scripts')
    await expect(relay).toHaveAttribute('src', '/frame/mock.html')
    const inside = page.frames().find((frame) => frame.url().endsWith('/frame/mock.html'))
    expect(inside).toBeDefined()
    const reach = await inside?.evaluate(() => {
      const attempt = (read: () => unknown): string => {
        try {
          return `read: ${String(read())}`
        } catch (error) {
          return `refused: ${(error as Error).name}`
        }
      }
      return { origin: window.origin, storage: attempt(() => localStorage.length), cookie: attempt(() => document.cookie), parent: attempt(() => (parent as Window).document.title), token: attempt(() => (parent as Window).document.querySelector('meta')) }
    })
    expect(reach?.origin).toBe('null')
    expect(reach?.storage).toMatch(/^refused/)
    expect(reach?.parent).toMatch(/^refused/)
    expect(reach?.token).toMatch(/^refused/)
  })

  test('is served by a page that has a policy of its own, that carries no token, while the app’s page keeps its own', async ({ page, request }) => {
    await resetNode(request, { richRequests: true })
    const relay = await page.request.get('/frame/mock.html')
    const policy = relay.headers()['content-security-policy'] ?? ''
    expect(policy).toBe("default-src 'none'; script-src 'self'; style-src 'unsafe-inline'; img-src data:; media-src data:; font-src data:; form-action 'none'; base-uri 'none'; frame-ancestors 'self'; sandbox allow-scripts")
    expect(relay.headers()['x-content-type-options']).toBe('nosniff')
    expect(relay.headers()['permissions-policy']).toContain('microphone=()')
    expect(await relay.text()).not.toContain('agency-token')
    const app = await page.request.get('/desk')
    expect(app.headers()['content-security-policy']).toContain("style-src 'self'; img-src 'self' data:")
    expect(app.headers()['content-security-policy']).not.toContain('unsafe-inline')
  })

  for (const [index, type] of (['audio/mp4', 'audio/ogg'] as const).entries()) {
    test(`plays an ${type} tone it carries when the owner presses its control, and not before`, async ({ page, request }) => {
      await resetNode(request, { richRequests: true })
      const refused: string[] = []
      page.on('console', (message) => void (/Content Security Policy/.test(message.text()) && /media/.test(message.text()) && refused.push(message.text())))
      await withMock(page, TONES[index])
      const { nested } = await open(page)
      const player = nested.locator('audio')
      await expect(player).toBeVisible()
      const played = () => player.evaluate((sound: HTMLAudioElement) => sound.played.length)
      await page.waitForTimeout(500)
      expect(await played()).toBe(0)
      // The play button is the first control of the browser's own player.
      await player.click({ position: { x: 28, y: 27 } })
      // The test browser may come without a decoder for `audio/mp4`; there the policy letting the source through is what is seen.
      const isDecoded = await player.evaluate((sound: HTMLAudioElement, asked) => sound.canPlayType(asked) !== '', type)
      if (isDecoded || type === 'audio/ogg') await expect.poll(played).toBeGreaterThan(0)
      else await expect.poll(() => player.evaluate((sound: HTMLAudioElement) => sound.error?.code)).toBe(4)
      expect(refused).toEqual([])
      expect(hits).toEqual([])
    })
  }

  test('is a frame of a fixed height with a scroll of its own, set by the screen and not by the mock', async ({ page, request }) => {
    await resetNode(request, { richRequests: true })
    await withMock(page)
    const { relay, nested } = await open(page)
    await expect(nested.locator('#tall')).toBeAttached()
    const box = await relay.boundingBox()
    expect(box?.height).toBeCloseTo(420, 0)
    const scrolls = await nested.locator('html').evaluate((root) => root.scrollHeight > root.clientHeight + 1000)
    expect(scrolls).toBe(true)
    await page.setViewportSize({ width: 390, height: 844 })
    expect((await relay.boundingBox())?.height).toBeCloseTo(340, 0)
  })

  test('says what the mock shows in words when its page cannot be had', async ({ page, request }) => {
    await resetNode(request, { richRequests: true })
    await withMock(page)
    await page.route('**/frame/mock.html', (route) => route.abort())
    await page.goto(`/desk?item=${REQUEST}`)
    await expect(page.getByText('The mock could not be drawn here. What it shows:')).toBeVisible({ timeout: 10_000 })
    await expect(page.getByText('A list of two rows and a button.')).toBeVisible()
    await expect(page.locator('iframe[title="Lead’s mock"]')).toHaveCount(0)
  })

  for (const theme of ['light', 'dark'] as const) {
    for (const [name, width, height] of [['phone', 390, 844], ['wide', 1280, 900]] as const) {
      test(`in ${theme} at ${name} width`, async ({ page, request }) => {
        await resetNode(request, { richRequests: true })
        await withMock(page)
        await page.setViewportSize({ width, height })
        const { nested } = await open(page, theme)
        await expect(nested.locator('#box')).toBeVisible()
        await page.locator('iframe[title="Lead’s mock"]').scrollIntoViewIfNeeded()
        // The frame is painted by a process of its own: the screenshot waits for it.
        await page.waitForTimeout(600)
        await screenshot(page, { path: `${DIRECTORY}/mock-${theme}-${name}.png`, animations: 'disabled' })
      })
    }
  }
})
