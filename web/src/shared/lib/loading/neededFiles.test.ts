// @vitest-environment jsdom
import { FilesLostError } from '../../../api/errors'

type Needed = typeof import('./neededFiles')

const SCRIPT = { headers: { 'content-type': 'text/javascript; charset=utf-8' } }
const links = (): HTMLLinkElement[] => [...document.head.querySelectorAll<HTMLLinkElement>('link[rel=modulepreload]')]
const pathOf = (link: HTMLLinkElement): string => new URL(link.href).pathname
const end = (path: string, how: 'load' | 'error'): void => links().filter((link) => pathOf(link) === path).forEach((link) => link.dispatchEvent(new Event(how)))
/** How a promise stands once everything that is ready has run. */
const standing = async (promise: Promise<unknown>): Promise<unknown> => {
  await new Promise((done) => setTimeout(done, 0))
  return Promise.race([promise.then(() => 'here', (reason: unknown) => reason), Promise.resolve('waiting')])
}

describe('an import that waits for the scripts it needs', () => {
  let importOnceHere: <Loaded>(paths: readonly string[], load: () => Promise<Loaded>, withStyles?: (load: () => Promise<Loaded>) => Promise<Loaded>) => Promise<Loaded>
  let isKnown: boolean
  const send = vi.fn<typeof fetch>()

  beforeEach(async () => {
    isKnown = true
    vi.resetModules()
    vi.stubGlobal('fetch', send.mockReset())
    Object.defineProperty(HTMLLinkElement.prototype, 'relList', { configurable: true, value: { supports: () => isKnown } })
    const needed: Needed = await import('./neededFiles')
    importOnceHere = (paths, load, withStyles = (once) => once()) => needed.importOnceHere(paths, load, withStyles)
  })
  afterEach(() => {
    links().forEach((link) => link.remove())
    Reflect.deleteProperty(HTMLLinkElement.prototype, 'relList')
    vi.unstubAllGlobals()
  })

  it('imports once every script is here, and asks for no style sheet', async () => {
    const load = vi.fn(() => Promise.resolve('part'))
    const asked = importOnceHere(['/assets/part.js', '/assets/below.js', '/assets/part.css'], load)
    expect(links().map(pathOf)).toEqual(['/assets/part.js', '/assets/below.js'])
    expect(links().every((link) => link.crossOrigin === '')).toBe(true)
    end('/assets/part.js', 'load')
    expect(await standing(asked)).toBe('waiting')
    expect(load).not.toHaveBeenCalled()
    end('/assets/below.js', 'load')
    await expect(asked).resolves.toBe('part')
    expect(send).not.toHaveBeenCalled()
  })

  it('asks once for a script that two imports need, also when it is here already', async () => {
    const both = Promise.all([importOnceHere(['/assets/below.js'], () => Promise.resolve(1)), importOnceHere(['/assets/below.js'], () => Promise.resolve(2))])
    expect(links()).toHaveLength(1)
    end('/assets/below.js', 'load')
    await expect(both).resolves.toEqual([1, 2])
    await expect(importOnceHere(['/assets/below.js'], () => Promise.resolve(3))).resolves.toBe(3)
    expect(links()).toHaveLength(1)
  })

  /** A part and the script it needs. */
  const PART = ['/assets/part.js', '/assets/below.js']

  /** A script lost at its first request: nothing was imported. */
  const loseOnce = async (load: () => Promise<unknown>): Promise<void> => {
    const asked = importOnceHere(PART, load)
    end('/assets/part.js', 'load')
    end('/assets/below.js', 'error')
    await expect(asked).rejects.toThrow('/assets/below.js')
  }

  it('imports nothing where a script did not come, and says that a file was lost', async () => {
    const load = vi.fn(() => Promise.resolve('part'))
    const asked = importOnceHere(['/assets/part.js', '/assets/below.js'], load)
    end('/assets/part.js', 'load')
    end('/assets/below.js', 'error')
    expect((await asked.catch((reason: unknown) => reason) as Error).name).toBe('FilesLostError')
    expect(load).not.toHaveBeenCalled()
    expect(links().map(pathOf)).toEqual(['/assets/part.js'])
  })

  it('asks for a script that was lost with a plain request, and imports once it can be had again', async () => {
    const load = vi.fn(() => Promise.resolve('part'))
    await loseOnce(load)
    send.mockResolvedValueOnce(new Response('export {}', SCRIPT))
    await expect(importOnceHere(PART, load)).resolves.toBe('part')
    expect(send.mock.calls.map(([path]) => path)).toEqual(['/assets/below.js'])
    expect(links().map(pathOf)).toEqual(['/assets/part.js'])
  })

  it('leaves the own script, once lost, to the import, which then asks for it once', async () => {
    const load = vi.fn(() => Promise.resolve('part'))
    const asked = importOnceHere(PART, load)
    end('/assets/below.js', 'load')
    end('/assets/part.js', 'error')
    await expect(asked).rejects.toThrow('/assets/part.js')
    await expect(importOnceHere(PART, load)).resolves.toBe('part')
    expect(send).not.toHaveBeenCalled()
    expect(load).toHaveBeenCalledTimes(1)
  })

  const broken = () => new Response(new ReadableStream({ start: (stream) => stream.error(new TypeError('dropped')) }), SCRIPT)
  for (const [name, answer] of [
    ['no answer', () => Promise.reject(new TypeError('Failed to fetch'))],
    ['an error', () => Promise.resolve(new Response('export {}', { ...SCRIPT, status: 503 }))],
    ['a page in its place', () => Promise.resolve(new Response('<!doctype html>', { headers: { 'content-type': 'text/html' } }))],
    ['an answer that breaks off', () => Promise.resolve(broken())],
  ] as const) {
    it(`takes a script as lost again by ${name}, and asks anew the next time`, async () => {
      const load = vi.fn(() => Promise.resolve('part'))
      await loseOnce(load)
      send.mockImplementationOnce(answer)
      await expect(importOnceHere(PART, load)).rejects.toThrow('/assets/below.js')
      expect(load).not.toHaveBeenCalled()
      send.mockResolvedValueOnce(new Response('export {}', SCRIPT))
      await expect(importOnceHere(PART, load)).resolves.toBe('part')
    })
  }

  it('asks for the scripts and the style sheets at once, and imports once both are here', async () => {
    const load = vi.fn(() => Promise.resolve('part'))
    let dress = (): void => undefined
    const asked = importOnceHere(['/assets/part.js'], load, async (once) => {
      expect(links().map(pathOf)).toEqual(['/assets/part.js'])
      await new Promise<void>((done) => { dress = done })
      return once()
    })
    end('/assets/part.js', 'load')
    expect(await standing(asked)).toBe('waiting')
    expect(load).not.toHaveBeenCalled()
    dress()
    await expect(asked).resolves.toBe('part')
  })

  it('tells the loss of a style sheet, and leaves no failure untold where the scripts were lost with it', async () => {
    const untold = vi.fn()
    process.on('unhandledRejection', untold)
    const load = vi.fn(() => Promise.resolve('part'))
    const lostStyle = new Error('Unable to preload CSS')
    const asked = importOnceHere(['/assets/part.js'], load, () => Promise.reject(lostStyle))
    await expect(asked).rejects.toBe(lostStyle)
    end('/assets/part.js', 'error')
    await new Promise((done) => setTimeout(done, 20))
    process.off('unhandledRejection', untold)
    expect(untold).not.toHaveBeenCalled()
    expect(load).not.toHaveBeenCalled()
  })

  it('leaves the asking to the import in a browser that does not say how a request ahead ended', async () => {
    isKnown = false
    await expect(importOnceHere(['/assets/below.js'], () => Promise.resolve('part'))).resolves.toBe('part')
    expect(links()).toEqual([])
  })

  it('tells a script that did not come from one that fails by itself', async () => {
    const lost = await importOnceHere([], () => Promise.reject(new TypeError('Importing a module script failed.'))).catch((reason: unknown) => reason)
    expect((lost as Error).name).toBe('FilesLostError')
    expect((lost as Error).cause).toEqual(new TypeError('Importing a module script failed.'))
    const own = new RangeError('its own')
    await expect(importOnceHere([], () => Promise.reject(own))).rejects.toBe(own)
  })
})

it('a lost file is tried again as a request without an answer is', () => {
  expect(new FilesLostError()).toBeInstanceOf(TypeError)
})
