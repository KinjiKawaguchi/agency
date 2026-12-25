// @vitest-environment jsdom
import { readFileSync } from 'node:fs'
import { join } from 'node:path'

// The script of the page that draws a mock (public/frame/mock.js) is run here against a stand-in for the app's window as its parent: it must take one string, from the parent only, once,
// clean the author's HTML in a document that is never drawn, and put it in a nested frame that has an empty sandbox, set before the HTML is given; and the words must stand in place of a
// frame that has moved by itself.
const SOURCE = readFileSync(join(process.cwd(), 'public/frame/mock.js'), 'utf8')
/** The protocol's sample of two tones, one `audio/mp4` on the `audio` and one `audio/ogg` on a `source` in it. */
const TONES = (JSON.parse(readFileSync(join(process.cwd(), '../testdata/request-mock-audio.sample.json'), 'utf8')) as { explanation: { parts: Array<{ type: string; html: string }> } }).explanation.parts.filter((part) => part.type === 'mock')
const SOUND = 'data:audio/mp4;base64,AAAA'

interface Run {
  frame: () => HTMLIFrameElement | null
  deliver: (data: unknown, from?: unknown) => void
  parent: { postMessage: ReturnType<typeof vi.fn> }
  srcdocs: string[]
  sandboxAtSrcdoc: Array<string | null>
}

// Records what the sandbox was at the moment the HTML was given to a frame: it has to be set first. The record is the current run's.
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

function run(parser: typeof DOMParser = DOMParser): Run {
  document.body.innerHTML = ''
  srcdocs = []
  sandboxAtSrcdoc = []
  const parent = { postMessage: vi.fn() }
  const listeners: Array<(event: MessageEvent) => void> = []
  new Function('parent', 'addEventListener', 'document', 'DOMParser', SOURCE)(parent, (_type: string, listener: (event: MessageEvent) => void) => listeners.push(listener), document, parser)
  return {
    frame: () => document.querySelector('iframe'),
    deliver: (data, from = parent) => listeners.forEach((listener) => listener({ data, source: from } as unknown as MessageEvent)),
    parent,
    get srcdocs() {
      return srcdocs
    },
    get sandboxAtSrcdoc() {
      return sandboxAtSrcdoc
    },
  }
}

const mock = (html: string, fallback = 'In words.') => JSON.stringify({ html, fallback })
const drawn = (html: string): Document => {
  const page = run()
  page.deliver(mock(html))
  return new DOMParser().parseFromString(page.srcdocs[0] ?? '', 'text/html')
}

describe('the relay page of the mock frame', () => {
  it('says once, to its parent, that it is ready, and nothing else', () => {
    const page = run()
    expect(page.parent.postMessage).toHaveBeenCalledTimes(1)
    expect(page.parent.postMessage).toHaveBeenCalledWith('agency-mock-ready', '*')
  })

  it('draws the mock in a nested frame with an empty sandbox, set before the HTML is given, and never in its own document', () => {
    const page = run()
    page.deliver(mock('<p id="author">Hello</p>'))
    const frame = page.frame()
    expect(frame).not.toBeNull()
    expect(frame?.getAttribute('sandbox')).toBe('')
    expect(page.sandboxAtSrcdoc).toEqual([''])
    expect(frame?.getAttribute('referrerpolicy')).toBe('no-referrer')
    expect(frame?.getAttribute('src')).toBeNull()
    expect(document.getElementById('author')).toBeNull()
    expect(document.body.innerHTML).not.toContain('Hello</p>\n')
    expect(page.srcdocs[0]).toContain('<p id="author">Hello</p>')
  })

  it('takes one string, from its parent only, and only once', () => {
    const page = run()
    page.deliver(mock('<p>a</p>'), window)
    page.deliver(mock('<p>a</p>'), null)
    page.deliver({ html: '<p>a</p>', fallback: 'x' })
    page.deliver(7)
    expect(page.frame()).toBeNull()
    page.deliver(mock('<p>first</p>'))
    page.deliver(mock('<p>second</p>'))
    expect(document.querySelectorAll('iframe')).toHaveLength(1)
    expect(page.srcdocs).toHaveLength(1)
    expect(page.srcdocs[0]).toContain('first')
  })

  it('draws nothing from a string that is not the mock it expects', () => {
    for (const bad of ['not json', 'null', '[]', JSON.stringify({ html: 1, fallback: 'x' }), JSON.stringify({ html: '<p>x</p>' })]) {
      const page = run()
      page.deliver(bad)
      expect(page.frame(), bad).toBeNull()
    }
  })

  it('puts the policy and the switch of DNS prefetch first in the head it parsed, whatever the author wrote', () => {
    for (const html of ['<p>no head</p>', '<!doctype html><html><head><title>T</title></head><body>x</body></html>', '<html><body><p>x</p>', '']) {
      const head = drawn(html).head
      const [first, second] = Array.from(head.children)
      expect(first?.getAttribute('http-equiv')).toBe('Content-Security-Policy')
      expect(first?.getAttribute('content')).toBe("default-src 'none'; style-src 'unsafe-inline'; img-src data:; media-src data:; font-src data:; form-action 'none'; base-uri 'none'")
      expect(second?.getAttribute('http-equiv')).toBe('x-dns-prefetch-control')
      expect(second?.getAttribute('content')).toBe('off')
    }
  })

  it('takes out what could fetch, navigate, submit or embed, so that a link or a refresh cannot move the frame', () => {
    const doc = drawn(`<meta http-equiv="refresh" content="0;url=http://evil.test/"><meta http-equiv="Content-Security-Policy" content="default-src *"><link rel="preconnect" href="http://evil.test"><link rel="dns-prefetch" href="//evil.test"><link rel="stylesheet" href="http://evil.test/a.css"><base href="http://evil.test/">
      <a id="a" href="http://evil.test/">go</a><a id="b" href="x" target="_self">self</a><area id="area" href="http://evil.test/"><form id="f" action="http://evil.test/"><button id="btn" formaction="http://evil.test/">s</button><input id="in"></form>
      <iframe src="http://evil.test/"></iframe><object data="http://evil.test/"></object><embed src="http://evil.test/"><script>alert(1)</script><img id="x" src="http://evil.test/p.png" srcset="http://evil.test/p.png 2x"><video src="http://evil.test/v"></video><audio src="http://evil.test/a"></audio>
      <svg><a id="sa" xlink:href="http://evil.test/"><text>t</text></a><image id="si" href="http://evil.test/p.png"/><use id="su" href="http://evil.test/x.svg#a"/></svg><div id="h" onclick="x()" onmouseover="y()" style="background:url(http://evil.test/b.png)">h</div>`)
    const html = doc.documentElement.outerHTML
    expect(html).not.toContain('evil.test/"')
    for (const tag of ['link', 'base', 'iframe', 'object', 'embed', 'script', 'form', 'video', 'audio']) expect(doc.querySelectorAll(tag), tag).toHaveLength(0)
    expect(Array.from(doc.querySelectorAll('meta[http-equiv]')).map((meta) => meta.getAttribute('http-equiv'))).toEqual(['Content-Security-Policy', 'x-dns-prefetch-control'])
    expect(doc.querySelector('meta[http-equiv="Content-Security-Policy"]')?.getAttribute('content')).not.toContain('*')
    for (const id of ['a', 'b', 'area', 'sa', 'si', 'su']) expect(doc.getElementById(id)?.hasAttribute('href') || doc.getElementById(id)?.hasAttribute('xlink:href'), id).toBe(false)
    expect(doc.getElementById('x')?.hasAttribute('src')).toBe(false)
    expect(doc.getElementById('x')?.hasAttribute('srcset')).toBe(false)
    expect(doc.getElementById('h')?.hasAttribute('onclick')).toBe(false)
    expect(doc.getElementById('h')?.hasAttribute('onmouseover')).toBe(false)
    // The words of the author's stay: what is left is a picture of the screen.
    expect(doc.body.textContent).toContain('go')
  })

  it('takes out the SVG animation that could give a link its address after the page is drawn', () => {
    const doc = drawn('<svg><a id="s"><set attributeName="href" to="http://evil.test/"/><text>s</text></a></svg><svg><a id="m"><animate attributeName="href" values="http://evil.test/"/><animateMotion path="M0 0"/><animateTransform attributeName="transform" type="rotate" to="9"/><discard/><text>m</text></a></svg>')
    for (const tag of ['set', 'animate', 'animateMotion', 'animateTransform', 'discard']) expect(doc.querySelectorAll(tag), tag).toHaveLength(0)
    expect(doc.documentElement.outerHTML.toLowerCase()).not.toMatch(/attributename|evil\.test/)
    expect(doc.getElementById('s')?.textContent).toBe('s')
  })

  /** A parser that reads the mock as the browser does for the first `settlesAfter` readings, and from then on gives each reading one more element, so that the text keeps changing. */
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

  it('draws only what is the same after one more cleaning, and the words for a page that never settles, after at most three cleanings', () => {
    // Every reading after the first adds an element, so no cleaning is ever the same as the one before it.
    const { parser, readings } = parserThatChangesFrom(1)
    const page = run(parser)
    page.deliver(mock('<p>x</p>', 'In words.'))
    expect(page.frame()).toBeNull()
    expect(document.querySelector('p')?.textContent).toBe('In words.')
    expect(readings()).toBe(3)
    // A stable mock is drawn, after two cleanings: the first and the one that shows nothing changes.
    const quiet = parserThatChangesFrom(Number.POSITIVE_INFINITY)
    const stable = run(quiet.parser)
    stable.deliver(mock('<p>x</p>'))
    expect(stable.frame()).not.toBeNull()
    expect(quiet.readings()).toBe(2)
  })

  it('draws a page that settles on the third cleaning, and not one that settles on the fourth', () => {
    // The first reading is of the author's page; the next two still change it; the third reading matches the second, so three cleanings are enough.
    const third = parserThatChangesFrom(0)
    class SettlesThird extends third.parser {
      override parseFromString(text: string, type: DOMParserSupportedType): Document {
        const doc = DOMParser.prototype.parseFromString.call(this, text, type) as Document
        count += 1
        if (count === 2) doc.body.append(doc.createElement('p'))
        return doc
      }
    }
    let count = 0
    const page = run(SettlesThird)
    page.deliver(mock('<p>x</p>'))
    expect(page.frame()).not.toBeNull()
    expect(count).toBe(3)
    count = 0
    class SettlesFourth extends third.parser {
      override parseFromString(text: string, type: DOMParserSupportedType): Document {
        const doc = DOMParser.prototype.parseFromString.call(this, text, type) as Document
        count += 1
        if (count === 2 || count === 3) doc.body.append(doc.createElement('p'))
        return doc
      }
    }
    const late = run(SettlesFourth)
    late.deliver(mock('<p>x</p>', 'In words.'))
    expect(late.frame()).toBeNull()
    expect(count).toBe(3)
  })

  it('keeps the author’s styles and a data: image, which are what a mock is made of', () => {
    const doc = drawn('<style>.a{color:red}</style><div class="a" style="margin:3px">x</div><img id="p" src="data:image/png;base64,AAAA" alt="p"><img id="q" src="DATA:IMAGE/gif;base64,AAAA">')
    expect(doc.querySelector('style')?.textContent).toBe('.a{color:red}')
    expect(doc.querySelector('.a')?.getAttribute('style')).toBe('margin:3px')
    expect(doc.getElementById('p')?.getAttribute('src')).toBe('data:image/png;base64,AAAA')
    expect(doc.getElementById('q')?.getAttribute('src')).toMatch(/^data:image\/gif/i)
  })

  it('does not keep a src that is a data: URL of something that is not an image', () => {
    const doc = drawn('<img id="p" src="data:text/html;base64,PHNjcmlwdD4="><img id="q" src="  javascript:alert(1)">')
    expect(doc.getElementById('p')?.hasAttribute('src')).toBe(false)
    expect(doc.getElementById('q')?.hasAttribute('src')).toBe(false)
  })

  it('keeps both tones of the protocol’s sample, each with its source as it was written', () => {
    expect(TONES).toHaveLength(2)
    for (const { html } of TONES) {
      const source = (doc: Document) => doc.querySelector('audio[src], audio > source[src]')?.getAttribute('src')
      const written = source(new DOMParser().parseFromString(html, 'text/html'))
      expect(written).toMatch(/^data:audio\/(mp4|ogg);/)
      expect(source(drawn(html))).toBe(written)
      expect(drawn(html).querySelector('audio')?.hasAttribute('controls')).toBe(true)
    }
  })

  it('keeps the source of a sound only when it is a data: URI of the two types, whatever the case and the white space around it', () => {
    for (const kept of [SOUND, 'data:audio/ogg;base64,AAAA', 'DATA:Audio/MP4;base64,AAAA', ' \n\tdata:audio/ogg,AAAA ', 'data:audio/mp4;codecs=mp4a.40.2;base64,AAAA']) {
      const doc = drawn(`<audio id="a" controls src="${kept}"></audio><audio controls><source id="s" src="${kept}"></audio>`)
      expect(doc.getElementById('a')?.getAttribute('src'), kept).toBe(kept)
      expect(doc.getElementById('s')?.getAttribute('src'), kept).toBe(kept)
    }
    const others = ['http://evil.test/a.mp4', '//evil.test/a.mp4', 'a.mp4', 'blob:x', 'data:audio/wav;base64,AAAA', 'data:audio/mp4a;base64,AAAA', 'data:video/mp4;base64,AAAA', 'data:text/html,audio/mp4;', 'data:image/png;base64,AAAA', 'data:;base64,AAAA', 'data:audio/mp4', 'x data:audio/mp4;base64,AAAA', '\u00a0data:audio/mp4;base64,AAAA']
    for (const taken of others) {
      const doc = drawn(`<audio id="a" controls src="${taken}"></audio><audio controls><source id="s" src="${taken}"></audio>`)
      expect(doc.getElementById('a')?.hasAttribute('src'), taken).toBe(false)
      expect(doc.getElementById('s')?.hasAttribute('src'), taken).toBe(false)
    }
  })

  it('keeps a source of a sound of up to 40,000 characters, the whole attribute counted, and no longer one', () => {
    const long = (characters: number) => SOUND.padEnd(characters, 'A')
    expect(drawn(`<audio controls src="${long(40_000)}"></audio>`).querySelector('audio')?.getAttribute('src')).toHaveLength(40_000)
    expect(drawn(`<audio controls src="${long(40_001)}"></audio>`).querySelector('audio')?.hasAttribute('src')).toBe(false)
    expect(drawn(`<audio controls src=" ${long(40_000)}"></audio>`).querySelector('audio')?.hasAttribute('src')).toBe(false)
    expect(drawn(`<audio controls><source src="${long(40_001)}"></audio>`).querySelector('source')?.hasAttribute('src')).toBe(false)
  })

  it('takes out a sound with no controls and every autoplay, so that a sound starts only on a press', () => {
    const doc = drawn(`<audio id="hidden" src="${SOUND}"></audio><audio id="shown" controls autoplay src="${SOUND}"></audio><p id="p" autoplay>x</p>`)
    expect(doc.getElementById('hidden')).toBeNull()
    expect(doc.getElementById('shown')).not.toBeNull()
    expect(doc.querySelectorAll('[autoplay]')).toHaveLength(0)
  })

  it('reads nothing of a sound before the press, and offers no download and no other device, whatever the page asked for', () => {
    for (const asked of ['', 'preload="auto" controlslist="" ', 'PRELOAD="metadata" controlsList="nofullscreen" ']) {
      const sound = drawn(`<audio controls ${asked}src="${SOUND}"></audio>`).querySelector('audio')
      expect(sound?.getAttribute('preload'), asked).toBe('none')
      expect(sound?.getAttribute('controlslist'), asked).toBe('nodownload noremoteplayback')
      expect(sound?.hasAttribute('disableremoteplayback'), asked).toBe(true)
    }
  })

  it('takes out a video, a track, and a source or an audio that is not a player’s own, and leaves a picture its data: image', () => {
    const doc = drawn(`<video controls src="data:video/mp4;base64,AAAA"><source src="${SOUND}"></video><audio id="a" controls src="${SOUND}"><track src="data:text/vtt,x"><p><source src="${SOUND}"></p></audio>
      <picture><source srcset="http://evil.test/p.png" src="${SOUND}"><img id="i" src="data:image/png;base64,AAAA"></picture><svg><audio controls="" src="${SOUND}"></audio></svg><img id="j" src="${SOUND}">`)
    for (const tag of ['video', 'track', 'source']) expect(doc.querySelectorAll(tag), tag).toHaveLength(0)
    expect(Array.from(doc.querySelectorAll('audio')).map((sound) => sound.id)).toEqual(['a'])
    expect(doc.getElementById('i')?.getAttribute('src')).toBe('data:image/png;base64,AAAA')
    expect(doc.getElementById('j')?.hasAttribute('src')).toBe(false)
  })

  it('takes out every template: its content is in no list of the page’s elements, so nothing above would be kept in it', () => {
    const doc = drawn('<div id="host"><template><p>one</p></template><p id="p">x</p></div><svg><template></template></svg>')
    expect(doc.querySelectorAll('template')).toHaveLength(0)
    expect(doc.getElementById('p')).not.toBeNull()
  })

  it('puts the words in its place when the nested frame loads a second time, and draws them as plain text', () => {
    const page = run()
    page.deliver(mock('<a href="http://evil.test/">x</a>', '<b>Two</b> rows & a list'))
    // The frame is there as long as it has loaded once (jsdom loads a frame as it is put in, so the first load of a browser is counted already: the e2e spec checks it in one).
    const frame = page.frame() as HTMLIFrameElement
    expect(frame).not.toBeNull()
    frame.dispatchEvent(new Event('load'))
    expect(page.frame()).toBeNull()
    const words = document.querySelector('p')
    expect(words?.textContent).toBe('<b>Two</b> rows & a list')
    expect(words?.querySelector('b')).toBeNull()
  })

  it('puts the words in its place when it cannot clean the mock', () => {
    const page = run()
    const original = DOMParser.prototype.parseFromString
    DOMParser.prototype.parseFromString = () => {
      throw new Error('no')
    }
    try {
      page.deliver(mock('<p>x</p>', 'Words only.'))
    } finally {
      DOMParser.prototype.parseFromString = original
    }
    expect(page.frame()).toBeNull()
    expect(document.querySelector('p')?.textContent).toBe('Words only.')
  })
})
