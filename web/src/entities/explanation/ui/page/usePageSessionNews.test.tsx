import { act, renderHook } from '@testing-library/react'
import type { PageNews } from '../../model/places'
import { FROM_RELAY, FROM_RELAY_ABOUT } from './relayWords'
import { usePageSession, type PageCommand } from './usePageSession'

// What the session passes on of the page once it is drawn, and what it lets the app ask of the relay. What is held: news is taken only from the relay's own window, only once the page is drawn and only
// until it is ended; a command can be sent only while the page runs its scripts, and not after it was ended or the session was left.

const mocks = vi.hoisted(() => ({ isThreadApart: vi.fn<(ask: () => Promise<void>) => Promise<boolean>>() }))
vi.mock('./thread', async (original) => ({ ...(await original<typeof import('./thread')>()), isThreadApart: mocks.isThreadApart }))

const PLACES = `${FROM_RELAY_ABOUT.places}[{"id":"cost","heading":"Cost"}]`
const SELECTION = `${FROM_RELAY_ABOUT.selection}{"placeId":"cost","text":"Current cost","left":20,"bottom":60}`

function setup(isEngineMeasured = true) {
  const iframe = document.createElement('iframe')
  document.body.append(iframe)
  const post = vi.spyOn(iframe.contentWindow as Window, 'postMessage').mockImplementation(() => undefined)
  const news: PageNews[] = []
  const control: { current: ((command: PageCommand) => void) | null } = { current: null }
  const fetchLibrary = vi.fn(async () => new ArrayBuffer(0))
  const frame = { current: iframe }
  const hook = renderHook(() => usePageSession(frame, '<p>x</p>', 'In words.', 0, { fetchLibrary, isEngineMeasured, onNews: (one) => news.push(one), control }))
  const say = (data: unknown, source: unknown = iframe.contentWindow) => act(() => void window.dispatchEvent(new MessageEvent('message', { data, source: source as MessageEventSource })))
  const sent = () => post.mock.calls.map(([text]) => JSON.parse(text as string) as Record<string, unknown>)
  return { news, control, say, sent, hook, relay: iframe.contentWindow }
}

const settle = (ms: number) => act(async () => void (await vi.advanceTimersByTimeAsync(ms)))

async function drawn(isEngineMeasured = true) {
  const session = setup(isEngineMeasured)
  session.say(FROM_RELAY.ready)
  await settle(0)
  if (isEngineMeasured) session.say(FROM_RELAY.probeDone)
  await settle(0)
  session.say(FROM_RELAY.drawn)
  await settle(0)
  return session
}

describe('what the session passes on of a drawn page', () => {
  beforeEach(() => {
    vi.useFakeTimers()
    mocks.isThreadApart.mockImplementation(async (ask) => {
      await ask()
      return true
    })
  })
  afterEach(() => {
    vi.useRealTimers()
    document.body.innerHTML = ''
  })

  it('passes on the places, a pick and a recommendation once the page is drawn, and nothing before', async () => {
    const session = setup()
    session.say(PLACES)
    session.say(FROM_RELAY.drawn)
    session.say(FROM_RELAY.ready)
    await settle(0)
    session.say(PLACES)
    session.say(FROM_RELAY.probeDone)
    await settle(0)
    session.say(PLACES)
    expect(session.news).toEqual([])
    session.say(FROM_RELAY.drawn)
    await settle(0)
    session.say(PLACES)
    session.say(`${FROM_RELAY_ABOUT.picked}cost`)
    session.say(FROM_RELAY.pickEnded)
    session.say(`${FROM_RELAY_ABOUT.recommends}keep`)
    expect(session.news).toEqual([
      { kind: 'places', places: [{ id: 'cost', heading: 'Cost' }] },
      { kind: 'picked', id: 'cost' },
      { kind: 'pickEnded' },
      { kind: 'recommends', option: 'keep' },
    ])
  })

  it('takes news only from the relay’s window, and none of another shape', async () => {
    const session = await drawn()
    session.say(PLACES, window)
    session.say(PLACES, null)
    session.say({ kind: 'places' })
    session.say(`${FROM_RELAY_ABOUT.picked}has space`)
    expect(session.news).toEqual([])
  })

  it('takes no news after the page was ended', async () => {
    const session = await drawn()
    session.say(FROM_RELAY.moved)
    await settle(0)
    session.say(PLACES)
    session.say(SELECTION)
    expect(session.news).toEqual([])
  })

  it('takes a selection only from the active relay once its scripted page is drawn', async () => {
    const waiting = setup()
    waiting.say(SELECTION)
    expect(waiting.news).toEqual([])
    const active = await drawn()
    active.say(SELECTION, window)
    active.say(SELECTION, null)
    active.say(SELECTION, waiting.relay)
    expect(active.news).toEqual([])
    active.say(SELECTION)
    expect(active.news).toEqual([{ kind: 'selection', placeId: 'cost', text: 'Current cost', left: 20, bottom: 60 }])
    active.hook.unmount()
    active.say(SELECTION)
    expect(active.news).toHaveLength(1)
    const staticPage = await drawn(false)
    staticPage.say(SELECTION)
    expect(staticPage.news).toEqual([])
  })

  it('lets the app send a command while the page runs its scripts, and not after it ended or the session was left', async () => {
    const session = await drawn()
    expect(session.hook.result.current).toEqual({ name: 'running', scripts: true })
    session.control.current?.({ kind: 'show', place: 'cost' })
    expect(session.sent().at(-1)).toEqual({ kind: 'show', place: 'cost' })
    session.say(FROM_RELAY.moved)
    await settle(0)
    expect(session.control.current).toBeNull()
    const again = await drawn()
    again.hook.unmount()
    expect(again.control.current).toBeNull()
  })

  it('gives no way to send a command to a page whose scripts are off', async () => {
    const session = await drawn(false)
    expect(session.hook.result.current).toEqual({ name: 'running', scripts: false })
    expect(session.control.current).toBeNull()
  })
})
