import { firstPastTotal, loadLibraries, matchesIntegrity, type FetchLibrary } from './loadLibraries'
import type { LibraryRef } from './libraryRefs'
import { MAX_LIBRARIES_BYTES, MAX_LIBRARY_BYTES } from './pageLimits'

// The libraries a page names come from the home node and from nowhere else, and one that cannot be put in a page whole is left out, never trimmed or half taken.

const SCRIPT = 'https://cdn.jsdelivr.net/npm/acme-counter@1.2.3/dist/counter.min.js'
const STYLE = 'https://unpkg.com/acme-style@1.0.0/dist/style.css'
const ref = (url: string, kind: 'script' | 'style' | 'font' = 'script', integrity?: string): LibraryRef => ({ url, kind, integrity })
const bytes = (text: string): Uint8Array<ArrayBuffer> => new TextEncoder().encode(text) as Uint8Array<ArrayBuffer>
const answer = (body: string | Uint8Array<ArrayBuffer>): ArrayBuffer => (typeof body === 'string' ? bytes(body).buffer : body.buffer)
const signal = (): AbortSignal => new AbortController().signal
const refused = (): never => {
  throw new Error('HTTP 404')
}
/** A request the node never answers: it ends only when its signal aborts, as `fetch` does. */
const untilAborted = (signal: AbortSignal): Promise<ArrayBuffer> =>
  new Promise((_resolve, reject) => {
    const aborted = (): void => reject(new DOMException('aborted', 'AbortError'))
    if (signal.aborted) aborted()
    else signal.addEventListener('abort', aborted)
  })
const fetching = (answers: Record<string, () => ArrayBuffer | Promise<ArrayBuffer>>): FetchLibrary & ReturnType<typeof vi.fn> => vi.fn(async (url: string) => (answers[url] ?? refused)())

const hashOf = async (text: string, algorithm: 'SHA-256' | 'SHA-384'): Promise<string> => btoa(String.fromCharCode(...new Uint8Array(await crypto.subtle.digest(algorithm, bytes(text)))))

describe('the libraries of a page, from the node', () => {
  it('gives the text of each library that came, with the address the page wrote and its kind, in the order the page named them', async () => {
    const fetchLibrary = fetching({ [SCRIPT]: () => answer('window.counter = 1'), [STYLE]: () => answer('p { color: red }') })
    expect(await loadLibraries([ref(STYLE, 'style'), ref(SCRIPT)], fetchLibrary, signal())).toEqual([
      { url: STYLE, kind: 'style', text: 'p { color: red }' },
      { url: SCRIPT, kind: 'script', text: 'window.counter = 1' },
    ])
  })

  it('asks the node for the exact address the page wrote, once for each, with a request that stops when the signal it was given aborts', async () => {
    let asked: AbortSignal | undefined
    const fetchLibrary = vi.fn<FetchLibrary>((_url, signal) => ((asked = signal), untilAborted(signal)))
    const abort = new AbortController()
    const loading = loadLibraries([ref(SCRIPT)], fetchLibrary, abort.signal)
    expect(fetchLibrary).toHaveBeenCalledTimes(1)
    expect(fetchLibrary.mock.calls[0]?.[0]).toBe(SCRIPT)
    expect(asked?.aborted).toBe(false)
    abort.abort()
    expect(asked?.aborted).toBe(true)
    expect(await loading).toEqual([])
    const already = new AbortController()
    already.abort()
    const stopped = loadLibraries([ref(SCRIPT)], fetchLibrary, already.signal)
    expect(asked?.aborted).toBe(true)
    expect(await stopped).toEqual([])
  })

  it('leaves out a library the node does not have, one it cannot reach, and an empty one, and still gives the others', async () => {
    const fetchLibrary = fetching({
      [SCRIPT]: () => answer(''),
      [STYLE]: () => {
        throw new TypeError('network')
      },
      'https://unpkg.com/acme@1.0.0/b.js': () => answer('ok'),
    })
    const libraries = await loadLibraries([ref(SCRIPT), ref(STYLE, 'style'), ref('https://unpkg.com/acme@1.0.0/missing.js'), ref('https://unpkg.com/acme@1.0.0/b.js')], fetchLibrary, signal())
    expect(libraries.map((library) => library.url)).toEqual(['https://unpkg.com/acme@1.0.0/b.js'])
  })

  it('never asks for a font: the page is drawn without it', async () => {
    const fetchLibrary = fetching({})
    expect(await loadLibraries([ref('https://unpkg.com/acme@1.0.0/a.woff2', 'font')], fetchLibrary, signal())).toEqual([])
    expect(fetchLibrary).not.toHaveBeenCalled()
  })

  it.each([
    ['a closing script tag', 'var a = "</script><img src=x onerror=alert(1)>"'],
    ['a closing script tag in capitals', 'var a = "</SCRIPT>"'],
    ['a closing style tag', 'p::after { content: "</style>" }'],
    ['a comment opener', 'var a = "<!-- x"'],
  ])('leaves out a library that holds %s, since it could not be put in a page whole', async (_name, text) => {
    expect(await loadLibraries([ref(SCRIPT)], fetching({ [SCRIPT]: () => answer(text) }), signal())).toEqual([])
  })

  it('leaves out a library that is not text in UTF-8', async () => {
    expect(await loadLibraries([ref(SCRIPT)], fetching({ [SCRIPT]: () => answer(new Uint8Array(new Uint8Array([0x61, 0xff, 0xfe, 0x62]).buffer as ArrayBuffer)) }), signal())).toEqual([])
  })

  it('leaves out a library of more than the bound of one file, and takes one of exactly the bound', async () => {
    const over = new Uint8Array(new ArrayBuffer(MAX_LIBRARY_BYTES + 1)).fill(0x61)
    const exact = new Uint8Array(new ArrayBuffer(MAX_LIBRARY_BYTES)).fill(0x61)
    expect(await loadLibraries([ref(SCRIPT)], fetching({ [SCRIPT]: () => answer(over) }), signal())).toEqual([])
    expect((await loadLibraries([ref(SCRIPT)], fetching({ [SCRIPT]: () => answer(exact) }), signal())).map((library) => library.text.length)).toEqual([MAX_LIBRARY_BYTES])
  })

  it('takes libraries that add up to exactly the bound of all of them, and not one byte more', async () => {
    const two = ['https://unpkg.com/acme0@1.0.0/a.js', 'https://unpkg.com/acme1@1.0.0/a.js']
    const half = new Uint8Array(new ArrayBuffer(MAX_LIBRARIES_BYTES / 2)).fill(0x61)
    const exact = fetching(Object.fromEntries(two.map((url) => [url, () => answer(half)])))
    expect((await loadLibraries(two.map((url) => ref(url)), exact, signal())).map((library) => library.url)).toEqual(two)
    const over = fetching({ [two[0] as string]: () => answer(half), [two[1] as string]: () => answer(new Uint8Array(new ArrayBuffer(MAX_LIBRARIES_BYTES / 2 + 1)).fill(0x61)) })
    expect((await loadLibraries(two.map((url) => ref(url)), over, signal())).map((library) => library.url)).toEqual([two[0]])
  })

  it('stops at the bound of all the libraries of a page: the one that would pass it is left out, and so are the ones after it', async () => {
    const three = Array.from({ length: 3 }, (_, index) => `https://unpkg.com/acme${index}@1.0.0/a.js`)
    const large = new Uint8Array(new ArrayBuffer(Math.floor(MAX_LIBRARIES_BYTES / 2) - 1)).fill(0x61)
    const fetchLibrary = fetching(Object.fromEntries(three.map((url) => [url, () => answer(large)])))
    const libraries = await loadLibraries(three.map((url) => ref(url)), fetchLibrary, signal())
    expect(libraries.map((library) => library.url)).toEqual(three.slice(0, 2))
  })

  it('stops every request after the position where the libraries already answered pass the bound, without waiting for a slow one before it', async () => {
    const five = Array.from({ length: 5 }, (_, index) => `https://unpkg.com/acme${index}@1.0.0/a.js`)
    const full = new Uint8Array(new ArrayBuffer(MAX_LIBRARY_BYTES)).fill(0x61)
    const signals = new Map<string, AbortSignal>()
    let answerFirst: (body: ArrayBuffer) => void = () => undefined
    const fetchLibrary: FetchLibrary = (url, asked) => {
      signals.set(url, asked)
      if (url === five[0]) return new Promise((resolve) => (answerFirst = resolve))
      return url === five[4] ? untilAborted(asked) : Promise.resolve(answer(full))
    }
    const loading = loadLibraries(five.map((url) => ref(url)), fetchLibrary, signal())
    // Libraries 1, 2 and 3 alone pass the bound at position 3, whatever library 0 brings: library 4 is out, and its request stops while library 0 is still on its way.
    await vi.waitFor(() => expect(signals.get(five[4] as string)?.aborted).toBe(true), { timeout: 1000 })
    expect(five.slice(0, 4).map((url) => signals.get(url)?.aborted)).toEqual([false, false, false, false])
    answerFirst(answer('window.a = 1'))
    expect((await loading).map((library) => library.url)).toEqual(five.slice(0, 2))
  })

  it('finds the first position where the libraries answered so far pass the bound, one not yet answered counting as nothing', () => {
    expect(firstPastTotal([])).toBeUndefined()
    expect(firstPastTotal([MAX_LIBRARIES_BYTES, 0, undefined])).toBeUndefined()
    expect(firstPastTotal([undefined, MAX_LIBRARIES_BYTES, 1, 5])).toBe(2)
    expect(firstPastTotal([MAX_LIBRARIES_BYTES + 1, 1])).toBe(0)
  })

  describe('integrity', () => {
    it('takes a library whose bytes match the hash the page wrote, with any one of several, and with a hash of any of the three lengths', async () => {
      const text = 'window.counter = 1'
      const sha256 = `sha256-${await hashOf(text, 'SHA-256')}`
      const sha384 = `sha384-${await hashOf(text, 'SHA-384')}`
      for (const integrity of [sha256, sha384, `sha256-AAAA ${sha384}`, `${sha256}?opt`]) {
        expect((await loadLibraries([ref(SCRIPT, 'script', integrity)], fetching({ [SCRIPT]: () => answer(text) }), signal())).length, integrity).toBe(1)
      }
    })

    it('leaves out a library whose bytes do not match the hash the page wrote', async () => {
      const wrong = `sha256-${await hashOf('something else', 'SHA-256')}`
      expect(await loadLibraries([ref(SCRIPT, 'script', wrong)], fetching({ [SCRIPT]: () => answer('window.counter = 1') }), signal())).toEqual([])
      expect(await matchesIntegrity(bytes('a').buffer as ArrayBuffer, 'sha256-AAAA')).toBe(false)
    })

    it('checks nothing for a value with no hash this browser knows, as a browser does for a link', async () => {
      expect(await matchesIntegrity(bytes('a').buffer as ArrayBuffer, undefined)).toBe(true)
      expect(await matchesIntegrity(bytes('a').buffer as ArrayBuffer, 'md5-AAAA')).toBe(true)
    })
  })
})
