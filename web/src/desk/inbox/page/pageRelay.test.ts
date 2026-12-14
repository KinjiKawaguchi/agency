// @vitest-environment jsdom
import { readFileSync } from 'node:fs'
import { join } from 'node:path'
import { FROM_RELAY, FROM_RELAY_ABOUT, TO_GUARD } from './relayWords'

// The script of the page that draws a request's page (public/frame/page.js) is run here against a stand-in for the app's window as its parent. What is held: it takes the page from its parent only, once,
// as one string; it cleans the page in a document that is never drawn; it puts the policy, the switch of DNS prefetch and the guard first in the head; it puts the result in a nested frame whose sandbox
// is `allow-scripts` (or empty, with the scripts off), set before the HTML is given; it beats only while the frame answers; and it puts the words in place of a frame that moved. What the guard does in a
// browser is held by the browser tests (web/e2e/page.spec.ts and the spec files that web/e2e/pageRun.ts names): jsdom has no frames to run it in.
const SOURCE = readFileSync(join(process.cwd(), 'public/frame/page.js'), 'utf8')

const POLICY = "default-src 'none'; script-src 'unsafe-inline' 'unsafe-eval'; style-src 'unsafe-inline'; font-src data:; img-src data: blob:; media-src data: blob:; connect-src 'none'; form-action 'none'; base-uri 'none'"
const STATIC_POLICY = "default-src 'none'; style-src 'unsafe-inline'; img-src data:; font-src data:; form-action 'none'; base-uri 'none'"

let srcdocs: string[] = []
let sandboxAtSrcdoc: Array<string | null> = []
const original = Object.getOwnPropertyDescriptor(HTMLIFrameElement.prototype, 'srcdoc')

beforeAll(() => {
  Object.defineProperty(HTMLIFrameElement.prototype, 'srcdoc', {
    configurable: true,
    get() {
      return this.getAttribute('srcdoc') ?? ''
    },
    set(value: string) {
      srcdocs.push(value)
      sandboxAtSrcdoc.push(this.getAttribute('sandbox'))
      this.setAttribute('srcdoc', value)
    },
  })
})

afterAll(() => {
  if (original === undefined) Reflect.deleteProperty(HTMLIFrameElement.prototype, 'srcdoc')
  else Object.defineProperty(HTMLIFrameElement.prototype, 'srcdoc', original)
})

afterEach(() => vi.useRealTimers())

interface Run {
  parent: { postMessage: ReturnType<typeof vi.fn> }
  frame: () => HTMLIFrameElement | null
  deliver: (data: unknown, from?: unknown) => void
  /** Says something to the relay as the nested frame would. */
  fromFrame: (data: unknown) => void
}

function run(parser: typeof DOMParser = DOMParser): Run {
  document.body.innerHTML = ''
  srcdocs = []
  sandboxAtSrcdoc = []
  const parent = { postMessage: vi.fn() }
  const listeners: Array<(event: MessageEvent) => void> = []
  new Function('parent', 'addEventListener', 'document', 'DOMParser', SOURCE)(parent, (_type: string, listener: (event: MessageEvent) => void) => listeners.push(listener), document, parser)
  const frame = (): HTMLIFrameElement | null => document.querySelector('iframe')
  return {
    parent,
    frame,
    deliver: (data, from = parent) => listeners.forEach((listener) => listener({ data, source: from } as unknown as MessageEvent)),
    fromFrame: (data) => listeners.forEach((listener) => listener({ data, source: frame()?.contentWindow } as unknown as MessageEvent)),
  }
}

type Library = { url: string; kind: 'script' | 'style'; text: string }
const page = (html: string, options: { scripts?: boolean; libraries?: unknown[]; fallback?: string } = {}): string =>
  JSON.stringify({ kind: 'page', html, fallback: options.fallback ?? 'In words.', scripts: options.scripts ?? true, libraries: options.libraries ?? [] })
const drawn = (html: string, options: { scripts?: boolean; libraries?: unknown[] } = {}): Document => {
  const relay = run()
  relay.deliver(page(html, options))
  return new DOMParser().parseFromString(srcdocs[0] ?? '', 'text/html')
}
const SCRIPT = 'https://cdn.jsdelivr.net/npm/acme-counter@1.2.3/dist/counter.min.js'
const STYLE = 'https://unpkg.com/acme-style@1.0.0/dist/style.css'
const libraries = (...list: Library[]): Library[] => list

describe('the relay page of a request’s page', () => {
  it('says once, to its parent, that it is ready, and nothing else', () => {
    const relay = run()
    expect(relay.parent.postMessage).toHaveBeenCalledTimes(1)
    expect(relay.parent.postMessage).toHaveBeenCalledWith(FROM_RELAY.ready, '*')
  })

  it('says the words the app takes and no others: the relay’s copy of them is the app’s', () => {
    const words = [...Object.values(FROM_RELAY), ...Object.values(FROM_RELAY_ABOUT), ...Object.values(TO_GUARD)]
    for (const word of words) expect(SOURCE, word).toContain(`'${word}'`)
    const spoken = Array.from(SOURCE.matchAll(/'(agency-page-[a-z-]+ ?)'/g), (match) => match[1])
    expect(new Set(spoken)).toEqual(new Set([...words, 'agency-page-ping', 'agency-page-pong']))
  })

  it('has no way to reach anything: it asks no one, and puts no text of the author’s into its own document', () => {
    for (const forbidden of ['fetch(', 'XMLHttpRequest', 'WebSocket', 'EventSource', 'sendBeacon', 'importScripts', 'document.write', 'innerHTML', 'outerHTML =', 'insertAdjacentHTML', 'localStorage', 'sessionStorage', 'indexedDB', 'document.cookie', 'window.open', 'location.']) {
      expect(SOURCE.replace(/\/\/.*$/gm, ''), forbidden).not.toContain(forbidden)
    }
  })

  describe('the page it is given', () => {
    it('takes one string, from its parent only, and only once', () => {
      const relay = run()
      relay.deliver(page('<p>a</p>'), window)
      relay.deliver(page('<p>a</p>'), null)
      relay.deliver({ kind: 'page', html: '<p>a</p>', fallback: 'x', scripts: true })
      relay.deliver(7)
      expect(relay.frame()).toBeNull()
      relay.deliver(page('<p>first</p>'))
      relay.deliver(page('<p>second</p>'))
      expect(document.querySelectorAll('iframe')).toHaveLength(1)
      expect(srcdocs).toHaveLength(1)
      expect(srcdocs[0]).toContain('first')
    })

    it('draws nothing from a string that is not the page it expects', () => {
      for (const bad of ['not json', 'null', '[]', JSON.stringify({ kind: 'probe-ish' }), JSON.stringify({ kind: 'page', html: 1, fallback: 'x' }), JSON.stringify({ kind: 'page', html: '<p>x</p>' }), JSON.stringify({ html: '<p>x</p>', fallback: 'x' })]) {
        const relay = run()
        relay.deliver(bad)
        expect(relay.frame(), bad).toBeNull()
      }
    })

    it('does not draw the page when it is sent again after the words took its place', () => {
      const relay = run()
      relay.deliver(page('<p>a</p>', { scripts: true }))
      relay.frame()?.dispatchEvent(new Event('load'))
      expect(relay.frame()).toBeNull()
      relay.deliver(page('<p>again</p>'))
      expect(srcdocs).toHaveLength(1)
    })
  })

  describe('the frame', () => {
    it('is a nested frame whose sandbox is `allow-scripts` and nothing else, set before the HTML is given, and the author’s HTML is never in this document', () => {
      const relay = run()
      relay.deliver(page('<p id="author">Hello</p>'))
      const frame = relay.frame()
      expect(frame?.getAttribute('sandbox')).toBe('allow-scripts')
      expect(sandboxAtSrcdoc).toEqual(['allow-scripts'])
      expect(frame?.getAttribute('referrerpolicy')).toBe('no-referrer')
      expect(frame?.getAttribute('src')).toBeNull()
      expect(frame?.hasAttribute('allow')).toBe(false)
      expect(document.getElementById('author')).toBeNull()
      expect(srcdocs[0]).toContain('<p id="author">Hello</p>')
    })

    it('has an empty sandbox, set before the HTML is given, when the app says the scripts are off', () => {
      const relay = run()
      relay.deliver(page('<p>Hello</p><script>var a = 1</script>', { scripts: false }))
      expect(relay.frame()?.getAttribute('sandbox')).toBe('')
      expect(sandboxAtSrcdoc).toEqual([''])
    })

    it('takes anything but the word `true` for the scripts being off', () => {
      for (const scripts of ['true', 1, null, undefined, {}]) {
        const relay = run()
        relay.deliver(JSON.stringify({ kind: 'page', html: '<p>x</p>', fallback: 'x', scripts }))
        expect(relay.frame()?.getAttribute('sandbox'), String(scripts)).toBe('')
      }
    })
  })

  describe('the head of the page', () => {
    it('has the policy, then the guard, then the switch of DNS prefetch first, whatever the author wrote', () => {
      for (const html of ['<p>no head</p>', '<!doctype html><html><head><title>T</title></head><body>x</body></html>', '<html><body><p>x</p>', '', '<head><meta http-equiv="Content-Security-Policy" content="default-src *"></head>']) {
        const head = drawn(html).head
        const [policy, guard, prefetch] = Array.from(head.children)
        expect(policy?.getAttribute('http-equiv'), html).toBe('Content-Security-Policy')
        expect(policy?.getAttribute('content')).toBe(POLICY)
        expect(guard?.localName).toBe('script')
        expect(guard?.hasAttribute('data-agency-guard')).toBe(true)
        expect(prefetch?.getAttribute('http-equiv')).toBe('x-dns-prefetch-control')
        expect(prefetch?.getAttribute('content')).toBe('off')
        expect(head.querySelectorAll('meta[http-equiv="Content-Security-Policy"]')).toHaveLength(1)
      }
    })

    it('has a policy that names no host, no `*`, and no connection, in the page and in the policy of a page with its scripts off', () => {
      expect(POLICY).not.toMatch(/\*|https?:/)
      expect(drawn('<p>x</p>').head.querySelector('meta')?.getAttribute('content')).toBe(POLICY)
      const off = drawn('<p>x</p>', { scripts: false })
      expect(off.head.querySelector('meta')?.getAttribute('content')).toBe(STATIC_POLICY)
      expect(STATIC_POLICY).not.toMatch(/script-src|connect-src 'self'|\*/)
    })

    it('has the guard as the first script, with what it must do named in it, and only one, whatever the page carries', () => {
      const doc = drawn('<script data-agency-guard="">var forged = 1</script><script>var own = 1</script>')
      const scripts = Array.from(doc.querySelectorAll('script'))
      expect(scripts.map((script) => script.hasAttribute('data-agency-guard'))).toEqual([true, false])
      const guard = scripts[0]?.textContent ?? ''
      for (const name of ['RTCPeerConnection', 'webkitRTCPeerConnection', 'RTCDataChannel', 'RTCIceTransport', 'RTCSctpTransport', 'attachShadow', 'MutationObserver', 'iframe,frame,object,embed,portal,fencedframe', 'execCommand', 'stopImmediatePropagation', 'agency-page-pong', 'parseFromString', 'setHTMLUnsafe', 'parseHTMLUnsafe']) {
        expect(guard, name).toContain(name)
      }
      expect(guard).not.toContain('forged')
      expect(scripts[1]?.textContent).toBe('var own = 1')
    })

    it('has no script at all when the scripts are off, the page’s own and the guard', () => {
      const doc = drawn('<script>alert(1)</script><p>x</p><script src="x.js"></script>', { scripts: false })
      expect(doc.querySelectorAll('script')).toHaveLength(0)
      expect(doc.body.textContent).toContain('x')
    })
  })

  describe('what is taken out of the page', () => {
    const risky = `<meta http-equiv="refresh" content="0;url=http://evil.test/"><meta http-equiv="Content-Security-Policy" content="default-src *"><link rel="preconnect" href="http://evil.test"><link rel="dns-prefetch" href="//evil.test"><base href="http://evil.test/">
      <a id="a" href="http://evil.test/">go</a><a id="local" href="#section">here</a><area id="area" href="http://evil.test/"><form id="f" action="http://evil.test/"><button id="btn" formaction="http://evil.test/">s</button><input id="in"></form>
      <iframe src="http://evil.test/"></iframe><frameset></frameset><object data="http://evil.test/"></object><embed src="http://evil.test/"><applet code="x"></applet><img id="x" src="http://evil.test/p.png" srcset="http://evil.test/p.png 2x"><img id="pic" src="data:image/png;base64,AAAA">
      <video src="http://evil.test/v"></video><audio src="http://evil.test/a"></audio><portal src="http://evil.test/"></portal><fencedframe src="http://evil.test/"></fencedframe>
      <svg><a id="sa" xlink:href="http://evil.test/"><text>t</text></a><image id="si" href="http://evil.test/p.png"/><use id="su" href="http://evil.test/x.svg#a"/><use id="sl" href="#shape"/></svg>
      <div id="h" onclick="x()">h</div><video id="poster" poster="http://evil.test/p.png"></video><blockquote id="quote" cite="http://evil.test/q">q</blockquote><img id="odd" src="data:text/html,<p>x">`

    it.each([true, false])('takes out what could fetch, navigate, submit or embed, with the scripts on or off (%s)', (scripts) => {
      const doc = drawn(risky, { scripts })
      for (const tag of ['link', 'base', 'iframe', 'frame', 'frameset', 'object', 'embed', 'applet', 'form', 'video', 'audio', 'portal', 'fencedframe']) expect(doc.querySelectorAll(tag), tag).toHaveLength(0)
      expect(Array.from(doc.querySelectorAll('meta[http-equiv]')).map((meta) => meta.getAttribute('http-equiv'))).toEqual(['Content-Security-Policy', 'x-dns-prefetch-control'])
      for (const id of ['a', 'area', 'sa', 'si', 'su']) expect(doc.getElementById(id)?.hasAttribute('href') || doc.getElementById(id)?.hasAttribute('xlink:href'), id).toBe(false)
      expect(doc.getElementById('x')?.hasAttribute('src')).toBe(false)
      expect(doc.getElementById('x')?.hasAttribute('srcset')).toBe(false)
      expect(doc.getElementById('pic')?.getAttribute('src')).toBe('data:image/png;base64,AAAA')
      expect(doc.getElementById('odd')?.hasAttribute('src')).toBe(false)
      expect(doc.getElementById('quote')?.hasAttribute('cite')).toBe(false)
      expect(doc.getElementById('local')?.getAttribute('href')).toBe('#section')
      expect(doc.getElementById('sl')?.getAttribute('href')).toBe('#shape')
      expect(doc.documentElement.outerHTML).not.toMatch(/evil\.test\/[^"']*"/)
      // The words stay: what is left is the page without what reaches out.
      expect(doc.body.textContent).toContain('go')
    })

    describe('the content of a template', () => {
      const inTemplate = '<p id="stay">kept</p><iframe id="f" srcdoc="x"></iframe><a id="a" href="http://evil.test/">go</a><object data="http://evil.test/"></object><script id="s" src="http://evil.test/x.js"></script><img id="i" src="http://evil.test/p.png"><div id="h" onclick="x()">h</div>'
      const contentOf = (doc: Document, selector: string): DocumentFragment => (doc.querySelector(selector) as HTMLTemplateElement).content

      it.each([true, false])('is cleaned as the page is, with the scripts on or off (%s)', (scripts) => {
        const content = contentOf(drawn(`<template id="t">${inTemplate}</template>`, { scripts }), '#t')
        for (const tag of ['iframe', 'object', 'script']) expect(content.querySelectorAll(tag), tag).toHaveLength(0)
        expect(content.getElementById('stay')?.textContent).toBe('kept')
        expect(content.getElementById('a')?.hasAttribute('href')).toBe(false)
        expect(content.getElementById('i')?.hasAttribute('src')).toBe(false)
        expect(content.getElementById('h')?.hasAttribute('onclick')).toBe(scripts)
      })

      it('is cleaned in a template within a template, however deep', () => {
        const doc = drawn(`<template id="t"><template id="u"><template id="v">${inTemplate}</template></template></template>`)
        const deepest = contentOf(doc, '#t').querySelector('#u') as HTMLTemplateElement
        const content = (deepest.content.querySelector('#v') as HTMLTemplateElement).content
        expect(content.querySelectorAll('iframe,object,script')).toHaveLength(0)
        expect(content.getElementById('a')?.hasAttribute('href')).toBe(false)
      })

      it.each([['shadowrootmode="open"'], ['shadowrootmode="closed"'], ['SHADOWROOTMODE=open'], ['shadowroot="open"'], ['shadowrootmode=open shadowrootclonable shadowrootserializable shadowrootdelegatesfocus']])(
        'is never a shadow root the parser makes: a template with %s has none of the attributes that make one',
        (attributes) => {
          const doc = drawn(`<div><template id="t" ${attributes}><iframe srcdoc="x"></iframe></template></div>`)
          const names = Array.from(doc.querySelectorAll('template')).flatMap((template) => template.getAttributeNames())
          expect(names.filter((name) => name.startsWith('shadowroot'))).toEqual([])
          expect(doc.documentElement.outerHTML.toLowerCase()).not.toContain('<iframe')
        },
      )

      it('loses only the attribute that makes a shadow root: the template and what is in it stay', () => {
        const doc = drawn('<template id="t" shadowrootmode="open" data-keep="1"><p id="stay">kept</p></template>')
        expect(doc.getElementById('t')?.getAttribute('data-keep')).toBe('1')
        expect(contentOf(doc, '#t').getElementById('stay')?.textContent).toBe('kept')
      })

      it('takes out a script in a template that names an address the app did not bring, and puts a library in as it does elsewhere', () => {
        const doc = drawn(`<template id="t"><script src="${SCRIPT}"></script></template>`, { libraries: libraries({ url: SCRIPT, kind: 'script', text: 'var lib = 1' }) })
        expect(Array.from(contentOf(doc, '#t').querySelectorAll('script')).map((script) => script.textContent)).toEqual(['var lib = 1'])
      })
    })

    it('keeps `on...` handlers while scripts are on (they are the page’s own code, under its policy) and takes them out when they are off', () => {
      expect(drawn('<div id="h" onclick="x()">h</div>').getElementById('h')?.getAttribute('onclick')).toBe('x()')
      expect(drawn('<div id="h" onclick="x()" onmouseover="y()">h</div>', { scripts: false }).getElementById('h')?.hasAttribute('onclick')).toBe(false)
    })

    it('takes out the SVG animation that could give a link its address after the page is drawn', () => {
      const doc = drawn('<svg><a id="s"><set attributeName="href" to="http://evil.test/"/><text>s</text></a></svg><svg><a id="m"><animate attributeName="href" values="http://evil.test/"/><animateMotion path="M0 0"/><animateTransform attributeName="transform" type="rotate" to="9"/><discard/><text>m</text></a></svg>')
      for (const tag of ['set', 'animate', 'animateMotion', 'animateTransform', 'discard']) expect(doc.querySelectorAll(tag), tag).toHaveLength(0)
      expect(doc.documentElement.outerHTML.toLowerCase()).not.toMatch(/attributename|evil\.test/)
    })

    it.each([['importmap'], ['speculationrules'], ['text/plain'], ['application/json'], ['module '], ['text/babel']])('takes out a script of the type %j, which is not code the page runs', (type) => {
      const doc = drawn(`<script type="${type}">{"imports":{"x":"http://evil.test/"}}</script><script>var kept = 1</script>`)
      const bodies = Array.from(doc.querySelectorAll('script:not([data-agency-guard])')).map((script) => script.textContent)
      // A module is code and stays; the rest is gone, and the page's plain script stays.
      expect(bodies).toContain('var kept = 1')
      if (type.trim() !== 'module') expect(bodies).toHaveLength(1)
    })
  })

  describe('the libraries', () => {
    it('puts a library the app brought in the page as inline code, in the place of the element that named it, and a style as inline style', () => {
      const doc = drawn(`<link rel="stylesheet" href="${STYLE}"><script src="${SCRIPT}" integrity="sha384-AAAA" crossorigin></script><script>var own = 1</script>`, {
        libraries: libraries({ url: SCRIPT, kind: 'script', text: 'window.counter = 1' }, { url: STYLE, kind: 'style', text: 'p { color: red }' }),
      })
      expect(doc.querySelectorAll('link')).toHaveLength(0)
      expect(Array.from(doc.querySelectorAll('script:not([data-agency-guard])')).map((script) => [script.getAttribute('src'), script.textContent])).toEqual([
        [null, 'window.counter = 1'],
        [null, 'var own = 1'],
      ])
      expect(doc.querySelector('style')?.textContent).toBe('p { color: red }')
    })

    it('takes out a script or a style that names an address the app did not bring, listed or not', () => {
      const doc = drawn(`<script src="${SCRIPT}"></script><script src="https://evil.test/a.js"></script><link rel="stylesheet" href="${STYLE}"><link rel="stylesheet" href="https://evil.test/a.css">`, {
        libraries: libraries({ url: SCRIPT, kind: 'script', text: 'ok = 1' }),
      })
      expect(doc.querySelectorAll('script:not([data-agency-guard])')).toHaveLength(1)
      expect(doc.querySelectorAll('link,style')).toHaveLength(0)
    })

    it('puts a library in only for the address as the page wrote it, byte for byte, never for another spelling of it', () => {
      const doc = drawn(`<script src="${SCRIPT.replace('cdn.jsdelivr.net', 'CDN.jsdelivr.net')}"></script><script src="${SCRIPT} "></script><script src="${SCRIPT.toUpperCase()}"></script>`, {
        libraries: libraries({ url: SCRIPT, kind: 'script', text: 'ok = 1' }),
      })
      const kept = Array.from(doc.querySelectorAll('script:not([data-agency-guard])')).map((script) => script.textContent)
      // The one spelling that is the same once its white space is gone is the library; the other two are not.
      expect(kept).toEqual(['ok = 1'])
    })

    it('does not put a library in the other kind of element than the one it was brought for', () => {
      const doc = drawn(`<script src="${STYLE}"></script><link rel="stylesheet" href="${SCRIPT}">`, {
        libraries: libraries({ url: SCRIPT, kind: 'script', text: 'ok = 1' }, { url: STYLE, kind: 'style', text: 'p {}' }),
      })
      expect(doc.querySelectorAll('script:not([data-agency-guard]),style,link')).toHaveLength(0)
    })

    it('does not put in a library whose text could end its element early, or is off the shape it expects', () => {
      const bad = [
        { url: SCRIPT, kind: 'script', text: 'a = "</script><img src=x onerror=1>"' },
        { url: STYLE, kind: 'style', text: 'p::after { content: "</STYLE>" }' },
        { url: 'https://unpkg.com/acme@1.0.0/c.js', kind: 'script', text: 'a = "<!--"' },
        { url: 'https://unpkg.com/acme@1.0.0/d.js', kind: 'font', text: 'x' },
        { url: 'https://unpkg.com/acme@1.0.0/e.js', kind: 'script', text: 7 },
        null,
        'x',
      ]
      const html = `<script src="${SCRIPT}"></script><link rel="stylesheet" href="${STYLE}"><script src="https://unpkg.com/acme@1.0.0/c.js"></script><script src="https://unpkg.com/acme@1.0.0/d.js"></script><script src="https://unpkg.com/acme@1.0.0/e.js"></script>`
      const doc = drawn(html, { libraries: bad })
      expect(doc.querySelectorAll('script:not([data-agency-guard]),style,link')).toHaveLength(0)
    })

    it('takes a list that is not a list for no libraries', () => {
      const relay = run()
      relay.deliver(JSON.stringify({ kind: 'page', html: `<script src="${SCRIPT}"></script>`, fallback: 'x', scripts: true, libraries: 'x' }))
      expect(new DOMParser().parseFromString(srcdocs[0] ?? '', 'text/html').querySelectorAll('script:not([data-agency-guard])')).toHaveLength(0)
    })

    it('puts no library in a page whose scripts are off', () => {
      const doc = drawn(`<script src="${SCRIPT}"></script><link rel="stylesheet" href="${STYLE}">`, {
        scripts: false,
        libraries: libraries({ url: SCRIPT, kind: 'script', text: 'ok = 1' }, { url: STYLE, kind: 'style', text: 'p {}' }),
      })
      expect(doc.querySelectorAll('script,style,link')).toHaveLength(0)
    })
  })

  describe('a page that does not settle', () => {
    /** A parser that reads the page as the browser does for the first `settlesAfter` readings, and from then on gives each reading one more element, so that the text keeps changing. */
    function parserThatChangesFrom(settlesAfter: number): { parser: typeof DOMParser; readings: () => number } {
      let readings = 0
      class Changing extends DOMParser {
        override parseFromString(text: string, type: DOMParserSupportedType): Document {
          const doc = super.parseFromString(text, type)
          readings += 1
          if (readings > settlesAfter) doc.body.append(doc.createElement('p'))
          return doc
        }
      }
      return { parser: Changing, readings: () => readings }
    }

    it('draws the words and not the page, after at most three cleanings', () => {
      const { parser, readings } = parserThatChangesFrom(1)
      const relay = run(parser)
      relay.deliver(page('<p>x</p>', { fallback: 'In words.' }))
      expect(relay.frame()).toBeNull()
      expect(document.querySelector('p')?.textContent).toBe('In words.')
      expect(readings()).toBe(3)
    })

    it('draws a page that is the same after one more cleaning, which takes two', () => {
      const quiet = parserThatChangesFrom(Number.POSITIVE_INFINITY)
      const relay = run(quiet.parser)
      relay.deliver(page('<p>x</p>'))
      expect(relay.frame()).not.toBeNull()
      // Two cleanings, and one more reading of what is drawn for its places.
      expect(quiet.readings()).toBe(3)
    })

    it('draws the words when the page cannot be read at all', () => {
      class Throwing extends DOMParser {
        override parseFromString(): Document {
          throw new Error('no')
        }
      }
      const relay = run(Throwing)
      relay.deliver(page('<p>x</p>', { fallback: 'In words.' }))
      expect(relay.frame()).toBeNull()
      expect(document.querySelector('p')?.textContent).toBe('In words.')
    })
  })

  describe('the words after the page', () => {
    it('says drawn when the frame has loaded the page, and, when it loads again, says moved, takes the frame away and shows the words as plain text', () => {
      const relay = run()
      // jsdom loads a frame as it is put in, so the first load of a browser is counted already: the browser tests check the two loads of a real frame.
      relay.deliver(page('<p>x</p>', { scripts: false, fallback: '<b>words</b>' }))
      expect(relay.parent.postMessage.mock.calls).toEqual([[FROM_RELAY.ready, '*'], [FROM_RELAY.drawn, '*'], [`${FROM_RELAY_ABOUT.places}[]`, '*']])
      relay.parent.postMessage.mockClear()
      relay.frame()?.dispatchEvent(new Event('load'))
      expect(relay.parent.postMessage.mock.calls).toEqual([[FROM_RELAY.moved, '*']])
      expect(relay.frame()).toBeNull()
      expect(document.body.textContent).toBe('<b>words</b>')
      expect(document.body.querySelector('b')).toBeNull()
    })
  })

  describe('the heartbeat', () => {
    /** The relay with its page drawn (jsdom loads the frame as it is put in); the frame's window answers `ping` only when the test says so. */
    function beating(scripts: boolean) {
      vi.useFakeTimers()
      const relay = run()
      relay.deliver(page('<p>x</p>', { scripts }))
      const frame = relay.frame() as HTMLIFrameElement
      const ping = vi.spyOn(frame.contentWindow as Window, 'postMessage').mockImplementation(() => undefined)
      relay.parent.postMessage.mockClear()
      const beats = (): number => relay.parent.postMessage.mock.calls.filter(([word]) => word === FROM_RELAY.beat).length
      return { relay, ping, beats }
    }

    it('says beat once a second, and pings the frame each time, for as long as the frame answers', () => {
      const { relay, ping, beats } = beating(true)
      for (let second = 1; second <= 3; second += 1) {
        vi.advanceTimersByTime(1_000)
        expect(beats()).toBe(second)
        expect(ping).toHaveBeenCalledTimes(second)
        expect(ping).toHaveBeenLastCalledWith('agency-page-ping', '*')
        relay.fromFrame('agency-page-pong')
      }
    })

    it('stops saying beat when the frame does not answer, and goes on when it does again', () => {
      const { relay, beats } = beating(true)
      vi.advanceTimersByTime(1_000)
      expect(beats()).toBe(1)
      vi.advanceTimersByTime(5_000)
      expect(beats()).toBe(1)
      relay.fromFrame('agency-page-pong')
      vi.advanceTimersByTime(1_000)
      expect(beats()).toBe(2)
    })

    it('takes the answer from the frame’s own window and from nothing else', () => {
      const { relay, beats } = beating(true)
      vi.advanceTimersByTime(1_000)
      relay.deliver('agency-page-pong')
      relay.deliver('agency-page-pong', window)
      relay.fromFrame('agency-page-pong ')
      relay.fromFrame({ pong: true })
      vi.advanceTimersByTime(3_000)
      expect(beats()).toBe(1)
    })

    it('says nothing, and pings no one, while the scripts are off', () => {
      const { ping, beats } = beating(false)
      vi.advanceTimersByTime(10_000)
      expect(beats()).toBe(0)
      expect(ping).not.toHaveBeenCalled()
    })
  })

  describe('the probe', () => {
    it('keeps its thread busy for a moment and says it is done, once, when its parent asks, and for no one else', () => {
      const relay = run()
      relay.parent.postMessage.mockClear()
      relay.deliver(JSON.stringify({ kind: 'probe' }), window)
      relay.deliver(JSON.stringify({ kind: 'probe' }), null)
      expect(relay.parent.postMessage).not.toHaveBeenCalled()
      const before = performance.now()
      relay.deliver(JSON.stringify({ kind: 'probe' }))
      expect(performance.now() - before).toBeGreaterThanOrEqual(149)
      expect(relay.parent.postMessage.mock.calls).toEqual([[FROM_RELAY.probeDone, '*']])
      relay.deliver(JSON.stringify({ kind: 'probe' }))
      expect(relay.parent.postMessage).toHaveBeenCalledTimes(1)
    })

    it('still takes the page after it', () => {
      const relay = run()
      relay.deliver(JSON.stringify({ kind: 'probe' }))
      relay.deliver(page('<p>x</p>'))
      expect(relay.frame()).not.toBeNull()
    })
  })
})
