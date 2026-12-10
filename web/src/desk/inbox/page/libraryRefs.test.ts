// @vitest-environment jsdom
import { readFileSync } from 'node:fs'
import { join } from 'node:path'
import { libraryRefsOf } from './libraryRefs'
import { MAX_LIBRARIES } from './pageLimits'

// The libraries the app asks the node for are the ones the relay (public/frame/page.js) puts in the page, and no others: both read the page with the same two tests, and a page is run through both here.
const SOURCE = readFileSync(join(process.cwd(), 'public/frame/page.js'), 'utf8')

const SCRIPT = 'https://cdn.jsdelivr.net/npm/acme-counter@1.2.3/dist/counter.min.js'
const OTHER = 'https://unpkg.com/acme-other@2.0.0/dist/other.js'
const STYLE = 'https://unpkg.com/acme-style@1.0.0/dist/style.css'
const CDNJS = 'https://cdnjs.cloudflare.com/ajax/libs/acme/1.0.0/acme.min.css'

/** What the relay does with a page when it is given every library the app asked for, each with its address as its text: the addresses of the libraries it put in. */
function putInByRelay(html: string, libraries: Array<{ url: string; kind: 'script' | 'style' }>): string[] {
  const srcdocs: string[] = []
  const original = Object.getOwnPropertyDescriptor(HTMLIFrameElement.prototype, 'srcdoc')
  Object.defineProperty(HTMLIFrameElement.prototype, 'srcdoc', { configurable: true, get: () => '', set: (value: string) => void srcdocs.push(value) })
  try {
    document.body.innerHTML = ''
    const listeners: Array<(event: MessageEvent) => void> = []
    const parent = { postMessage: vi.fn() }
    new Function('parent', 'addEventListener', 'document', 'DOMParser', SOURCE)(parent, (_type: string, listener: (event: MessageEvent) => void) => listeners.push(listener), document, DOMParser)
    const message = JSON.stringify({ kind: 'page', html, fallback: 'x', scripts: true, libraries: libraries.map((library) => ({ ...library, text: `/*${library.url}*/` })) })
    listeners.forEach((listener) => listener({ data: message, source: parent } as unknown as MessageEvent))
  } finally {
    if (original === undefined) Reflect.deleteProperty(HTMLIFrameElement.prototype, 'srcdoc')
    else Object.defineProperty(HTMLIFrameElement.prototype, 'srcdoc', original)
  }
  return Array.from((srcdocs[0] ?? '').matchAll(/\/\*(https:[^*]*)\*\//g), (match) => match[1] ?? '')
}

const PAGES: Array<[string, string]> = [
  ['a script and a style', `<link rel="stylesheet" href="${STYLE}"><script src="${SCRIPT}"></script>`],
  ['a module script', `<script type="module" src="${SCRIPT}"></script>`],
  ['a script of a type that is code, in capitals', `<script type=" Text/JavaScript " src="${SCRIPT}"></script>`],
  ['a script of a type that is data', `<script type="importmap" src="${SCRIPT}"></script><script type="text/plain" src="${OTHER}"></script>`],
  ['a style whose rel has more than one word', `<link rel="stylesheet preload" href="${STYLE}"><link rel="alternate stylesheet" href="${CDNJS}">`],
  ['a style in capitals with white space around the address', `<link REL="StyleSheet" href="  ${STYLE}  ">`],
  ['a preload, a prefetch, an icon and a script given as a style', `<link rel="preload" href="${STYLE}"><link rel="prefetch" href="${OTHER}"><link rel="icon" href="${SCRIPT}"><link rel="stylesheet" href="${SCRIPT}">`],
  ['a style given as a script', `<script src="${STYLE}"></script>`],
  ['an address that is not on the list, among two that are', `<script src="https://evil.test/a.js"></script><script src="${SCRIPT}"></script><script src="${OTHER}?x=1"></script><link rel="stylesheet" href="${STYLE}">`],
  ['the same library twice', `<script src="${SCRIPT}"></script><script src="${SCRIPT}"></script>`],
  ['a script with the integrity of its bytes', `<script src="${SCRIPT}" integrity="sha384-AAAA" crossorigin="anonymous"></script>`],
  ['libraries in the body and in a template', `<body><template><script src="${OTHER}"></script></template><script src="${SCRIPT}"></script></body>`],
  ['no libraries', '<p>hello</p><script>var a = 1</script>'],
]

describe('the libraries a page names, as the app asks for them and as the relay puts them in', () => {
  it.each(PAGES)('agree for %s', (_name, html) => {
    const asked = libraryRefsOf(html)
    const inPage = putInByRelay(
      html,
      asked.map(({ url, kind }) => ({ url, kind: kind as 'script' | 'style' })),
    )
    expect(new Set(inPage)).toEqual(new Set(asked.map((ref) => ref.url)))
  })

  it('asks for what is on the list in the order the page names it, with the integrity the page wrote', () => {
    const refs = libraryRefsOf(`<link rel="stylesheet" href="${STYLE}"><script src="${SCRIPT}" integrity=" sha384-AAAA "></script><script src="${OTHER}"></script>`)
    expect(refs).toEqual([
      { url: STYLE, kind: 'style', integrity: undefined },
      { url: SCRIPT, kind: 'script', integrity: 'sha384-AAAA' },
      { url: OTHER, kind: 'script', integrity: undefined },
    ])
  })

  it('asks for no more than the bound, and for the first ones', () => {
    const many = Array.from({ length: MAX_LIBRARIES + 3 }, (_, index) => `<script src="https://unpkg.com/acme${index}@1.0.0/a.js"></script>`).join('')
    const refs = libraryRefsOf(many)
    expect(refs).toHaveLength(MAX_LIBRARIES)
    expect(refs[0]?.url).toBe('https://unpkg.com/acme0@1.0.0/a.js')
  })

  it('puts in no library that the app did not ask for, whatever the page names', () => {
    expect(putInByRelay(`<script src="${SCRIPT}"></script><link rel="stylesheet" href="${STYLE}">`, [])).toEqual([])
  })
})
