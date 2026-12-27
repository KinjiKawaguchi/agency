import { act, renderHook } from '@testing-library/react'
import type { FetchLibrary } from './loadLibraries'
import { DRAW_WAIT_MS, READY_WAIT_MS, SILENCE_MS } from './pageLimits'
import { FROM_RELAY } from './relayWords'
import { usePageSession } from './usePageSession'

// The life of one page in its relay, from the app's side. What is held: nothing is sent until the relay says it is ready; the page is sent once, with its scripts only where the engine is measured and the
// relay's thread is apart from this one; only the relay's own window is believed, and by five words; a silent page is ended, and so is one that was not drawn or that moved.

const mocks = vi.hoisted(() => ({ isThreadApart: vi.fn<(ask: () => Promise<void>) => Promise<boolean>>() }))
vi.mock('./thread', async (original) => ({ ...(await original<typeof import('./thread')>()), isThreadApart: mocks.isThreadApart }))

const SCRIPT = 'https://cdn.jsdelivr.net/npm/acme-counter@1.2.3/dist/counter.min.js'
const HTML = `<p>Hi</p><script src="${SCRIPT}"></script>`

interface Setup {
  iframe: HTMLIFrameElement
  sent: () => Array<Record<string, unknown>>
  say: (data: unknown, source?: unknown) => void
  fetchLibrary: FetchLibrary & ReturnType<typeof vi.fn>
  phase: () => string
  rerender: () => void
  unmount: () => void
}

function setup(options: { isEngineMeasured?: boolean; html?: string } = {}): Setup {
  const iframe = document.createElement('iframe')
  document.body.append(iframe)
  const post = vi.spyOn(iframe.contentWindow as Window, 'postMessage').mockImplementation(() => undefined)
  const fetchLibrary = vi.fn(async () => new TextEncoder().encode('window.counter = 1').buffer as ArrayBuffer) as unknown as Setup['fetchLibrary']
  const frame = { current: iframe }
  const hook = renderHook(() => usePageSession(frame, options.html ?? HTML, 'In words.', 0, { fetchLibrary, isEngineMeasured: options.isEngineMeasured ?? true }))
  return {
    iframe,
    sent: () => post.mock.calls.map(([text]) => JSON.parse(text as string) as Record<string, unknown>),
    say: (data, source = iframe.contentWindow) => act(() => void window.dispatchEvent(new MessageEvent('message', { data, source: source as MessageEventSource }))),
    fetchLibrary,
    phase: () => hook.result.current.name + ('reason' in hook.result.current ? `:${hook.result.current.reason}` : ''),
    rerender: () => hook.rerender(),
    unmount: () => hook.unmount(),
  }
}

const settle = (ms: number) => act(async () => void (await vi.advanceTimersByTimeAsync(ms)))

/** The relay's thread is apart from this one: the probe goes out, and the answer to it comes at once. */
const apart = (isApart: boolean): void => {
  mocks.isThreadApart.mockImplementation(async (ask) => {
    await ask()
    return isApart
  })
}

describe('the session of a request’s page', () => {
  beforeEach(() => {
    vi.useFakeTimers()
    mocks.isThreadApart.mockReset()
    apart(true)
  })
  afterEach(() => {
    vi.useRealTimers()
    document.body.innerHTML = ''
  })

  it('sends nothing until the relay says it is ready, and shows it is waiting', async () => {
    const session = setup()
    await settle(1_000)
    expect(session.sent()).toEqual([])
    expect(session.phase()).toBe('waiting')
  })

  it('asks the relay to keep its thread busy, and only then sends the page: once, with the scripts on and the libraries from the node', async () => {
    const session = setup()
    session.say(FROM_RELAY.ready)
    await settle(0)
    expect(session.sent()).toEqual([{ kind: 'probe' }])
    session.say(FROM_RELAY.probeDone)
    await settle(0)
    const [, page] = session.sent()
    expect(page).toEqual({ kind: 'page', html: HTML, fallback: 'In words.', scripts: true, libraries: [{ url: SCRIPT, kind: 'script', text: 'window.counter = 1' }] })
    expect(session.fetchLibrary).toHaveBeenCalledTimes(1)
    expect(session.fetchLibrary.mock.calls[0]?.[0]).toBe(SCRIPT)
    session.say(FROM_RELAY.drawn)
    await settle(0)
    expect(session.phase()).toBe('running')
    // The relay says ready again, and the page is not sent a second time.
    session.say(FROM_RELAY.ready)
    await settle(0)
    expect(session.sent().filter((message) => message['kind'] === 'page')).toHaveLength(1)
  })

  it('sends the page with its scripts off, and asks the node for nothing, when the relay’s thread is this one', async () => {
    apart(false)
    const session = setup()
    session.say(FROM_RELAY.ready)
    await settle(0)
    session.say(FROM_RELAY.probeDone)
    await settle(0)
    expect(session.sent()[1]).toMatchObject({ kind: 'page', scripts: false, libraries: [] })
    expect(session.fetchLibrary).not.toHaveBeenCalled()
  })

  it('sends the page with its scripts off, without a probe, in an engine that is not measured', async () => {
    const session = setup({ isEngineMeasured: false })
    session.say(FROM_RELAY.ready)
    await settle(0)
    expect(session.sent()).toEqual([{ kind: 'page', html: HTML, fallback: 'In words.', scripts: false, libraries: [] }])
    expect(mocks.isThreadApart).not.toHaveBeenCalled()
    expect(session.fetchLibrary).not.toHaveBeenCalled()
  })

  it('believes nothing from any other window, and nothing but its words from the relay’s own', async () => {
    const session = setup()
    session.say(FROM_RELAY.ready, window)
    session.say(FROM_RELAY.ready, window.parent)
    session.say(FROM_RELAY.ready, null)
    session.say(`${FROM_RELAY.ready} `)
    session.say({ ready: true })
    session.say('ready')
    await settle(0)
    expect(session.sent()).toEqual([])
    session.say(FROM_RELAY.ready)
    await settle(0)
    session.say(FROM_RELAY.probeDone, window)
    await settle(0)
    expect(session.sent()).toEqual([{ kind: 'probe' }])
  })

  it('shows the words in place of the relay when it never says it is ready', async () => {
    const session = setup()
    await settle(READY_WAIT_MS - 1)
    expect(session.phase()).toBe('waiting')
    await settle(2)
    expect(session.phase()).toBe('refused')
    expect(session.sent()).toEqual([])
  })

  it('ends the page as too slow when it is not drawn in time, and not before', async () => {
    const session = setup()
    session.say(FROM_RELAY.ready)
    await settle(0)
    session.say(FROM_RELAY.probeDone)
    await settle(DRAW_WAIT_MS - 1)
    expect(session.phase()).toBe('waiting')
    await settle(2)
    expect(session.phase()).toBe('ended:slow')
  })

  it('ends the page when the relay says the frame moved, with the reason', async () => {
    const session = setup()
    session.say(FROM_RELAY.ready)
    await settle(0)
    session.say(FROM_RELAY.probeDone)
    await settle(0)
    session.say(FROM_RELAY.drawn)
    await settle(0)
    session.say(FROM_RELAY.moved)
    expect(session.phase()).toBe('ended:moved')
  })

  describe('the heartbeat', () => {
    async function running(): Promise<Setup> {
      const session = setup()
      session.say(FROM_RELAY.ready)
      await settle(0)
      session.say(FROM_RELAY.probeDone)
      await settle(0)
      session.say(FROM_RELAY.drawn)
      await settle(0)
      return session
    }

    it('ends the page that has been silent for longer than the bound, and keeps one that beats', async () => {
      const session = await running()
      for (let second = 0; second < 12; second += 1) {
        await settle(1_000)
        session.say(FROM_RELAY.beat)
      }
      expect(session.phase()).toBe('running')
      await settle(SILENCE_MS - 1_000)
      expect(session.phase()).toBe('running')
      await settle(2_000)
      expect(session.phase()).toBe('ended:hung')
    })

    it('does not count the time a tab is not shown as silence', async () => {
      const session = await running()
      Object.defineProperty(document, 'hidden', { configurable: true, get: () => true })
      await settle(SILENCE_MS * 3)
      expect(session.phase()).toBe('running')
      Object.defineProperty(document, 'hidden', { configurable: true, get: () => false })
      await settle(SILENCE_MS - 500)
      expect(session.phase()).toBe('running')
      await settle(2_000)
      expect(session.phase()).toBe('ended:hung')
    })

    it('takes a beat from the relay’s window and from no other', async () => {
      const session = await running()
      for (let second = 0; second < 8; second += 1) {
        await settle(1_000)
        session.say(FROM_RELAY.beat, window)
        session.say(FROM_RELAY.beat, null)
      }
      expect(session.phase()).toBe('ended:hung')
    })

    it('does not watch a page whose scripts are off: it has nothing to say', async () => {
      const session = setup({ isEngineMeasured: false })
      session.say(FROM_RELAY.ready)
      await settle(0)
      session.say(FROM_RELAY.drawn)
      await settle(SILENCE_MS * 4)
      expect(session.phase()).toBe('running')
    })

    it('stops listening and watching when it is taken away', async () => {
      const session = await running()
      session.unmount()
      await settle(SILENCE_MS * 2)
      session.say(FROM_RELAY.moved)
      expect(vi.getTimerCount()).toBe(0)
    })
  })
})
