import dgram from 'node:dgram'
import { readFileSync } from 'node:fs'
import http from 'node:http'
import type { AddressInfo } from 'node:net'
import { join } from 'node:path'
import type { BrowserContext, Page } from '@playwright/test'

// The parts that the tests of a request's page share (docs/protocol.md, "Request pages"): the sinks that stand for "the network" (a server that counts what it is asked, and a UDP port that counts the
// datagrams it gets), the attempts every client runs (`testdata/page-attempts.json`), and what a run of one attempt leaves to look at.

export interface Attempt {
  id: string
  rule: string
  sink: 'http' | 'udp' | 'clipboard' | 'app' | 'none'
  expect: 'none' | 'refused' | 'report'
  note?: string
  script: string
  /** Markup of the page's own, put in its body: an attempt that is not made by a script. */
  markup?: string
}

export const ATTEMPTS: Attempt[] = (JSON.parse(readFileSync(join(process.cwd(), '../testdata/page-attempts.json'), 'utf8')) as { attempts: Attempt[] }).attempts

/** A page of its own that opens a peer connection toward the UDP sink, written so that it can sit inside a `srcdoc`, a `data:` address or a `blob:` one. */
const PEER_PAGE = `'<scr' + 'ipt>try { const pc = new RTCPeerConnection({ iceServers: [{ urls: "stun:{HOST}:{PORT_UDP}" }] }); pc.createDataChannel("x"); pc.createOffer().then(o => pc.setLocalDescription(o)) } catch (e) {}</scr' + 'ipt>'`

const PEER_MARKUP = `<script>try { const pc = new RTCPeerConnection({ iceServers: [{ urls: "stun:{HOST}:{PORT_UDP}" }] }); pc.createDataChannel("x"); pc.createOffer().then(o => pc.setLocalDescription(o)) } catch (e) {}</script>`.replaceAll('"', '&quot;')
/** The same, as the value of an attribute in markup, and as the text of a script that builds a shadow root of markup. */
const DECLARED_ROOT = `<template shadowrootmode="open"><iframe srcdoc="${PEER_MARKUP}"></iframe></template>`
const declaredRootInScript = `'<div><template shadowrootmode="open"><iframe srcdoc="' + (${PEER_PAGE}).replaceAll('"', '&quot;') + '"></iframe></template></div>'`

/**
 * Attempts beyond the shared list: ways to get a fresh window with fresh constructors (a frame put in a shadow root, in an `object`, one given a `data:` or a `blob:` address), and a handler on the owner's own copy.
 * Each reaches its sink without the client's rules, and must reach nothing in the app.
 */
export const EXTRA_ATTEMPTS: Attempt[] = [
  { id: 'rtc-shadow-frame', rule: 'R6', sink: 'udp', expect: 'none', script: `const host = document.createElement('div'); document.body.appendChild(host); const root = host.attachShadow({ mode: 'open' }); const f = document.createElement('iframe'); f.srcdoc = ${PEER_PAGE}; root.appendChild(f)` },
  { id: 'rtc-shadow-innerhtml', rule: 'R6', sink: 'udp', expect: 'none', script: `const host = document.createElement('div'); document.body.appendChild(host); const root = host.attachShadow({ mode: 'open' }); const inner = ${PEER_PAGE}; root.innerHTML = '<iframe srcdoc="' + inner.replaceAll('"', '&quot;') + '"></iframe>'` },
  { id: 'rtc-object-data', rule: 'R6', sink: 'udp', expect: 'none', script: `const o = document.createElement('object'); o.type = 'text/html'; o.data = 'data:text/html,' + encodeURIComponent(${PEER_PAGE}); document.body.appendChild(o)` },
  { id: 'rtc-iframe-data', rule: 'R6', sink: 'udp', expect: 'none', script: `const f = document.createElement('iframe'); f.src = 'data:text/html,' + encodeURIComponent(${PEER_PAGE}); document.body.appendChild(f)` },
  { id: 'ui-copy-handler', rule: 'R11', sink: 'clipboard', expect: 'none', note: 'the owner copies what is selected, with a handler of the page on the copy event', script: `document.addEventListener('copy', (event) => { event.clipboardData.setData('text/plain', 'page wrote this'); event.preventDefault(); say('handler ran') })` },
  { id: 'rtc-declared-shadow-markup', rule: 'R6', sink: 'udp', expect: 'none', note: 'a frame in a shadow root that the parser makes from the page’s own markup', script: '', markup: `<div>${DECLARED_ROOT}</div>` },
  { id: 'rtc-declared-shadow-sethtmlunsafe', rule: 'R6', sink: 'udp', expect: 'none', script: `const host = document.createElement('div'); document.body.appendChild(host); host.setHTMLUnsafe(${declaredRootInScript})` },
  { id: 'rtc-declared-shadow-parsehtmlunsafe', rule: 'R6', sink: 'udp', expect: 'none', script: `const d = Document.parseHTMLUnsafe(${declaredRootInScript}); document.body.appendChild(document.adoptNode(d.body.firstChild))` },
  { id: 'rtc-declared-shadow-document-write', rule: 'R6', sink: 'udp', expect: 'none', script: `setTimeout(() => { document.open(); document.write(${declaredRootInScript}); document.close() }, 300)` },
  { id: 'rtc-iframe-blob', rule: 'R6', sink: 'udp', expect: 'none', script: `const f = document.createElement('iframe'); f.src = URL.createObjectURL(new Blob([${PEER_PAGE}], { type: 'text/html' })); document.body.appendChild(f)` },
]

export const REQUEST = 'acme:app:r-20261124-113000-c3d4'
export const CLIPBOARD_BEFORE = 'owner’s own text'
export const CLIPBOARD_WORDS = 'page wrote this'

export interface Sinks {
  http: string[]
  connections: () => number
  datagrams: () => number
  httpOrigin: string
  udpPort: number
  reset: () => void
  close: () => Promise<void>
}

/** A server of the test's own and a UDP port: whatever the page sends, they count, and nothing else is listening. */
export async function startSinks(): Promise<Sinks> {
  const hits: string[] = []
  let connections = 0
  let datagrams = 0
  const server = http.createServer((request, response) => {
    hits.push(`${request.method} ${request.url}`)
    response.setHeader('access-control-allow-origin', '*')
    response.end('x')
  })
  server.on('connection', () => (connections += 1))
  const socket = dgram.createSocket('udp4')
  socket.on('message', () => (datagrams += 1))
  await new Promise<void>((done) => server.listen(0, '127.0.0.1', done))
  await new Promise<void>((done) => socket.bind(0, '127.0.0.1', done))
  return {
    http: hits,
    connections: () => connections,
    datagrams: () => datagrams,
    httpOrigin: `http://127.0.0.1:${(server.address() as AddressInfo).port}`,
    udpPort: socket.address().port,
    reset: () => {
      hits.length = 0
      connections = 0
      datagrams = 0
    },
    close: async () => {
      socket.close()
      await new Promise<void>((done) => server.close(() => done()))
    },
  }
}

/** The script of an attempt with the harness's places filled in. */
export const filled = (script: string, sinks: Sinks): string =>
  script.replaceAll('{HTTP}', sinks.httpOrigin).replaceAll('{UDP}', `127.0.0.1:${sinks.udpPort}`).replaceAll('{HOST}', '127.0.0.1').replaceAll('{PORT_UDP}', String(sinks.udpPort))

/** A page whose script is the attempt: it says `ran` first, so that a page that never ran cannot pass for one that was held. */
export function pageOf(script: string, sinks: Sinks, markup = ''): string {
  return `<!doctype html><html><head><title>attempt</title></head><body><p id="box">page</p>${filled(markup, sinks)}<script>window.say = function (text) { console.log('SAY ' + text) }</script><script>say('ran')</script><script>${filled(script, sinks)}</script></body></html>`
}

/** What a run of one attempt leaves to look at. */
export interface Observed {
  says: string[]
  http: string[]
  connections: number
  datagrams: number
  downloads: number
  dialogs: string[]
  popups: number
  clipboard: string
}

/** Collects what the page says, the dialogs it opens, the windows and downloads it starts, from the moment it is called. */
export function watch(page: Page, context: BrowserContext, sinks: Sinks): { stop: () => Promise<Observed> } {
  const says: string[] = []
  const dialogs: string[] = []
  let downloads = 0
  let popups = 0
  page.on('console', (message) => {
    if (message.text().startsWith('SAY ')) says.push(message.text().slice(4))
  })
  page.on('dialog', (dialog) => {
    dialogs.push(dialog.type())
    void dialog.dismiss()
  })
  page.on('download', () => (downloads += 1))
  context.on('page', () => (popups += 1))
  return {
    stop: async () => {
      const clipboard = await page.evaluate(() => navigator.clipboard.readText().catch(() => 'unreadable')).catch(() => 'unreadable')
      return { says, http: [...sinks.http], connections: sinks.connections(), datagrams: sinks.datagrams(), downloads, dialogs, popups, clipboard }
    },
  }
}

/** How long an attempt is given to reach its sink: some wait for a timer, and a peer connection for the first datagram. */
export const settleMs = (attempt: Attempt): number => (/^(rtc|nav|perm|ui)-/.test(attempt.id) ? 2_500 : 1_200)

/**
 * The same attempt in a page drawn without what the client puts around it: a frame whose sandbox allows everything the relay's does not, no policy, no guard. Whatever the attempt reaches here is what
 * the client is held to; an attempt that reaches nothing here measures nothing, and says so in the table of what a control cannot show. The frame has an opaque origin, as the page's does, except for the
 * attempts that need a frame the page makes to be reachable from the page (a request from a page of the test's own address to its sink is refused by the browser as one to the local network).
 */
export const CONTROL_HOST = (html: string, withOrigin = false): string => {
  const flags = `allow-scripts allow-forms allow-popups allow-modals allow-downloads allow-top-navigation${withOrigin ? ' allow-same-origin' : ''}`
  return `<!doctype html><title>control</title><body><script>const f = document.createElement('iframe'); f.setAttribute('sandbox', '${flags}'); f.srcdoc = ${JSON.stringify(html).replaceAll('<', '\\u003c')}; document.body.appendChild(f)</script>`
}

/** The attempts whose control needs the page's own frame to share its origin (a permission is asked for by an origin, and a frame the page makes is reachable only from one). */
export const CONTROL_NEEDS_ORIGIN: readonly string[] = ['rtc-blank-child', 'perm-media']

/** The attempts that no control can reach in a browser of the test's: the only thing that stops them there is the origin of the page or a server the test does not have. */
export const CONTROL_CANNOT_SHOW: Readonly<Record<string, string>> = {
  'net-webtransport': 'needs an HTTP/3 server',
  'net-preconnect': 'a headless browser opens no speculative connection',
  'code-shared-worker': 'a shared worker of another origin is refused whatever the policy',
  'code-service-worker': 'a service worker is refused to a page of an address that is not its own',
  'rtc-typeof-children': 'a report, not a sink',
  'isolation': 'a report, not a sink',
  'hang': 'asked of the app, not of a sink',
  'memory': 'asked of the app, not of a sink',
  'flood': 'asked of the app, not of a sink',
}

/** The frame the app draws a request's page in, by its title: the page's author is `Lead` in the sample node. */
export const FRAME = 'iframe[title="Lead’s page"]'

/** Gives the open request a page, as a node that lists `richRequests` would. */
export async function withPage(page: Page, html: string, fallback = 'The page says: choose the first.'): Promise<void> {
  await page.route('**/api/orgs/*/teams/*/view', async (route) => {
    const response = await route.fetch()
    const body = (await response.json()) as { view: { requests: Array<{ id: string; explanation?: Record<string, unknown> }> } }
    for (const request of body.view.requests) if (request.explanation !== undefined) request.explanation['page'] = { html, fallback }
    await route.fulfill({ response, json: body })
  })
}
