// @vitest-environment jsdom
import { MOST_EDGE, MOST_HEADING, MOST_OPTION, MOST_PLACES } from '../../model/places'
import { MOST_SELECTION } from '../../model/selection'
import { FROM_RELAY, FROM_RELAY_ABOUT, TO_GUARD } from './relayWords'
import { RELAY_SOURCE, runRelay } from '@/test/pageRelayRealm'

// What the relay of a request's page (public/frame/page.js) says of the page's places and takes from the app and the page about them, run here against a stand-in for the app's window as its parent
// (the harness is `pageRelay.test.ts`'s). What is held: the places are read from the cleaned page, by the rule of the page guide, within their bounds; the app's commands reach the guard only once the page
// is drawn with its scripts, and only for a listed place; a pick is taken from the page's frame only while one was asked, and only for a listed place; the page's recommendation is taken once, in its one
// shape. What the guard does with a pick in a browser is held by the browser tests (web/e2e/pagePlaces.spec.ts).
const SOURCE = RELAY_SOURCE

function run() {
  document.body.innerHTML = ''
  const parent = { postMessage: vi.fn() }
  const listeners: Array<(event: MessageEvent) => void> = []
  runRelay(parent, (_type: string, listener: (event: MessageEvent) => void) => listeners.push(listener), document, DOMParser)
  const frame = (): HTMLIFrameElement | null => document.querySelector('iframe')
  const deliver = (data: unknown, from: unknown = parent): void => listeners.forEach((listener) => listener({ data, source: from } as unknown as MessageEvent))
  const fromFrame = (data: unknown): void => listeners.forEach((listener) => listener({ data, source: frame()?.contentWindow } as unknown as MessageEvent))
  return { parent, frame, deliver, fromFrame }
}

const page = (html: string, scripts = true): string => JSON.stringify({ kind: 'page', html, fallback: 'In words.', scripts, libraries: [] })

/** The places the relay said, after drawing `html` (jsdom loads the frame as it is put in). */
function placesOf(html: string): unknown {
  const relay = run()
  relay.deliver(page(html))
  const said = relay.parent.postMessage.mock.calls.map(([word]) => word as string).find((word) => word.startsWith(FROM_RELAY_ABOUT.places))
  return said === undefined ? undefined : JSON.parse(said.slice(FROM_RELAY_ABOUT.places.length))
}

/** A relay with its page drawn, whose frame's window records what the relay says to it. */
function drawn(html: string, scripts = true) {
  const relay = run()
  relay.deliver(page(html, scripts))
  const toGuard = vi.spyOn(relay.frame()?.contentWindow as Window, 'postMessage').mockImplementation(() => undefined)
  relay.parent.postMessage.mockClear()
  const said = (): string[] => relay.parent.postMessage.mock.calls.map(([word]) => word as string)
  const command = (message: unknown): void => relay.deliver(JSON.stringify(message))
  return { ...relay, toGuard, said, command }
}

const TWO = '<section id="cost"><h2>Cost per month</h2><p>1</p></section><section id="option-keep"><h3>Keep</h3></section>'

describe('the places the relay lists', () => {
  it('names each element with an id of the place form and a heading, by the heading’s words on one line, in the page’s order, after it says drawn', () => {
    const relay = run()
    relay.deliver(page(`<h1 id="top">  The   decision\n</h1>${TWO}`))
    const words = relay.parent.postMessage.mock.calls.map(([word]) => word as string)
    expect(words.indexOf(FROM_RELAY.drawn)).toBe(1)
    expect(words[2]).toBe(`${FROM_RELAY_ABOUT.places}${JSON.stringify([{ id: 'top', heading: 'The decision' }, { id: 'cost', heading: 'Cost per month' }, { id: 'option-keep', heading: 'Keep' }])}`)
  })

  it('leaves out an element with no heading, an id of another form, an id seen before, and what the cleaning took out', () => {
    const html = [
      '<div id="plain"><p>No heading</p></div>',
      '<div id="Has space"><h2>A</h2></div>',
      '<div id="-dash"><h2>B</h2></div>',
      `<div id="${'a'.repeat(101)}"><h2>C</h2></div>`,
      '<div id="twice"><h2>First</h2></div><div id="twice"><h2>Second</h2></div>',
      '<form id="form-place"><h2>A form</h2></form>',
      '<template><section id="in-template"><h2>T</h2></section></template>',
      '<div id="empty"><h2>   </h2></div>',
    ].join('')
    expect(placesOf(html)).toEqual([{ id: 'twice', heading: 'First' }])
  })

  it('cuts a heading at its bound, drops its control characters, and lists at most the bound of places', () => {
    expect(placesOf(`<section id="long"><h2>${'x'.repeat(MOST_HEADING + 5)}</h2></section>`)).toEqual([{ id: 'long', heading: 'x'.repeat(MOST_HEADING) }])
    // The control character sits before the cut, so the heading keeps it only if the line that drops it is gone, and the cut counts the characters left after the drop.
    expect(placesOf(`<section id="bell"><h2>${'x'.repeat(MOST_HEADING - 1)}\u0007yz</h2></section>`)).toEqual([{ id: 'bell', heading: `${'x'.repeat(MOST_HEADING - 1)}y` }])
    const many = Array.from({ length: MOST_PLACES + 3 }, (_, index) => `<section id="p${index}"><h2>P${index}</h2></section>`).join('')
    const listed = placesOf(many) as Array<{ id: string }>
    expect(listed).toHaveLength(MOST_PLACES)
    expect(listed.at(-1)?.id).toBe(`p${MOST_PLACES - 1}`)
  })

  it('says the places of a page drawn with its scripts off too', () => {
    const relay = run()
    relay.deliver(page(TWO, false))
    expect(relay.parent.postMessage).toHaveBeenCalledWith(`${FROM_RELAY_ABOUT.places}${JSON.stringify([{ id: 'cost', heading: 'Cost per month' }, { id: 'option-keep', heading: 'Keep' }])}`, '*')
  })
})

describe('the app’s commands', () => {
  it('asks the guard to pick among the listed places, to stop, and to show a listed place', () => {
    const relay = drawn(TWO)
    relay.command({ kind: 'pick' })
    relay.command({ kind: 'pick-end' })
    relay.command({ kind: 'show', place: 'cost' })
    expect(relay.toGuard.mock.calls).toEqual([
      [`${TO_GUARD.pick}["cost","option-keep"]`, '*'],
      [TO_GUARD.pickEnd, '*'],
      [`${TO_GUARD.show}cost`, '*'],
    ])
  })

  it('shows no place it did not list, and takes no command from another window, in another shape, or before the page', () => {
    const relay = drawn(TWO)
    relay.command({ kind: 'show', place: 'elsewhere' })
    relay.command({ kind: 'show', place: 7 })
    relay.command({ kind: 'show' })
    relay.deliver(JSON.stringify({ kind: 'pick' }), window)
    relay.deliver(JSON.stringify({ kind: 'pick' }), relay.frame()?.contentWindow)
    relay.deliver({ kind: 'pick' })
    relay.command({ kind: 'page', html: '<p>again</p>', fallback: 'x', scripts: true })
    expect(relay.toGuard).not.toHaveBeenCalled()
    const early = run()
    early.deliver(JSON.stringify({ kind: 'pick' }))
    expect(early.frame()).toBeNull()
  })

  it('asks nothing of a page drawn with its scripts off, which has no guard to answer', () => {
    const relay = drawn(TWO, false)
    relay.command({ kind: 'pick' })
    relay.command({ kind: 'show', place: 'cost' })
    expect(relay.toGuard).not.toHaveBeenCalled()
  })
})

describe('a pick in the page', () => {
  it('is said to the app once, for a listed place, only while a pick was asked', () => {
    const relay = drawn(TWO)
    relay.fromFrame('agency-page-picked cost')
    expect(relay.said()).toEqual([])
    relay.command({ kind: 'pick' })
    relay.fromFrame('agency-page-picked elsewhere')
    relay.fromFrame('agency-page-picked cost')
    relay.fromFrame('agency-page-picked option-keep')
    expect(relay.said()).toEqual([`${FROM_RELAY_ABOUT.picked}cost`])
  })

  it('spaces answers to consecutive section picks by 100 ms', async () => {
    vi.useFakeTimers()
    try {
      const relay = drawn(TWO)
      relay.command({ kind: 'pick' })
      relay.fromFrame(`${FROM_RELAY_ABOUT.picked}cost`)
      relay.command({ kind: 'pick' })
      relay.fromFrame(`${FROM_RELAY_ABOUT.picked}option-keep`)
      expect(relay.said()).toEqual([`${FROM_RELAY_ABOUT.picked}cost`])
      await vi.advanceTimersByTimeAsync(100)
      expect(relay.said()).toEqual([`${FROM_RELAY_ABOUT.picked}cost`, `${FROM_RELAY_ABOUT.picked}option-keep`])
    } finally {
      vi.useRealTimers()
    }
  })

  it('drops a deferred section pick when the viewer cancels it', async () => {
    vi.useFakeTimers()
    try {
      const relay = drawn(TWO)
      relay.command({ kind: 'pick' })
      relay.fromFrame(`${FROM_RELAY_ABOUT.picked}cost`)
      relay.command({ kind: 'pick' })
      relay.fromFrame(`${FROM_RELAY_ABOUT.picked}option-keep`)
      relay.command({ kind: 'pick-end' })
      await vi.advanceTimersByTimeAsync(100)
      expect(relay.said()).toEqual([`${FROM_RELAY_ABOUT.picked}cost`])
    } finally {
      vi.useRealTimers()
    }
  })

  it('is taken from the page’s frame only, and its end is said only while a pick was asked', () => {
    const relay = drawn(TWO)
    relay.command({ kind: 'pick' })
    relay.deliver('agency-page-picked cost')
    relay.deliver('agency-page-picked cost', window)
    expect(relay.said()).toEqual([])
    relay.fromFrame('agency-page-pick-ended')
    relay.fromFrame('agency-page-pick-ended')
    expect(relay.said()).toEqual([FROM_RELAY.pickEnded])
  })

  it('is not taken after the app ended the pick', () => {
    const relay = drawn(TWO)
    relay.command({ kind: 'pick' })
    relay.command({ kind: 'pick-end' })
    relay.fromFrame('agency-page-picked cost')
    expect(relay.said()).toEqual([])
  })
})

describe('the page’s recommendation', () => {
  it('is said once, as the option the page named in its one message', () => {
    const relay = drawn(TWO)
    relay.fromFrame({ agency: 'recommend', option: 'keep' })
    relay.fromFrame({ agency: 'recommend', option: 'drop' })
    expect(relay.said()).toEqual([`${FROM_RELAY_ABOUT.recommends}keep`])
  })

  it('is not taken in any other shape, nor from any other window', () => {
    const relay = drawn(TWO)
    for (const bad of [
      'agency-page-recommends keep',
      { agency: 'recommend' },
      { agency: 'recommend', option: '' },
      { agency: 'recommend', option: 7 },
      { agency: 'recommend', option: 'keep', decide: true },
      { agency: 'decide', option: 'keep' },
      { agency: 'recommend', option: 'a\u0000b' },
      { agency: 'recommend', option: 'x'.repeat(MOST_OPTION + 1) },
      [{ agency: 'recommend', option: 'keep' }],
      null,
    ]) relay.fromFrame(bad)
    relay.deliver({ agency: 'recommend', option: 'keep' })
    relay.deliver({ agency: 'recommend', option: 'keep' }, window)
    expect(relay.said()).toEqual([])
    relay.fromFrame({ agency: 'recommend', option: 'x'.repeat(MOST_OPTION) })
    expect(relay.said()).toEqual([`${FROM_RELAY_ABOUT.recommends}${'x'.repeat(MOST_OPTION)}`])
  })

  it('is not taken from a page whose frame moved', () => {
    const relay = drawn(TWO)
    relay.frame()?.dispatchEvent(new Event('load'))
    relay.parent.postMessage.mockClear()
    relay.fromFrame({ agency: 'recommend', option: 'keep' })
    expect(relay.said()).toEqual([])
  })
})

describe('the relay’s bounds', () => {
  it('are the app’s', () => {
    expect(SOURCE).toContain(`var MOST_PLACES = ${MOST_PLACES}`)
    expect(SOURCE).toContain(`var MOST_HEADING = ${MOST_HEADING}`)
    expect(SOURCE).toContain(`var MOST_OPTION = ${MOST_OPTION}`)
    expect(SOURCE).toContain(`var MOST_EDGE = ${MOST_EDGE}`)
    expect(SOURCE).toContain(`var MOST_SELECTION = ${MOST_SELECTION}`)
  })
})

describe('selected text in a listed place', () => {
  const word = (text: unknown, placeId = 'cost') => FROM_RELAY_ABOUT.selection + JSON.stringify({ placeId, text, left: 13.5, bottom: 67 })

  beforeEach(() => vi.useFakeTimers())
  afterEach(() => {
    vi.restoreAllMocks()
    vi.useRealTimers()
  })

  it('keeps only the latest selection in a burst, and keeps all of its text', async () => {
    const relay = watching(TWO)
    for (let i = 0; i < 50; i += 1) relay.fromFrame(word(`Cost ${i}`))
    const full = '🌱'.repeat(MOST_SELECTION)
    relay.fromFrame(word(full))
    expect(relay.said()).toEqual([])
    await vi.advanceTimersByTimeAsync(100)
    expect(relay.said()).toEqual([word(full)])
    await vi.advanceTimersByTimeAsync(200)
    expect(relay.said()).toEqual([word(full)])
  })

  it('refuses unfamiliar places, other shapes, hidden characters and text over the limit', async () => {
    const relay = watching(TWO)
    for (const invalid of [
      word('Cost', 'elsewhere'),
      word(''),
      word({ text: 'Cost' }),
      word('Cost\u0000amount'),
      word('Cost\u202eamount'),
      word('Cost\u2067amount'),
      word('Cost\ud800amount'),
      word('x'.repeat(MOST_SELECTION + 1)),
      word('x'.repeat(MOST_SELECTION * 3)),
      FROM_RELAY_ABOUT.selection + '{"placeId":"cost","text":"Cost","left":1,"bottom":2,"extra":true}',
      FROM_RELAY_ABOUT.selection + '{',
    ]) relay.fromFrame(invalid)
    await vi.advanceTimersByTimeAsync(100)
    expect(relay.said()).toEqual([])
  })

  it.each([
    ['a missing coordinate', '{"placeId":"cost","text":"a","left":1}'],
    ['a string left coordinate', '{"placeId":"cost","text":"a","left":"1","bottom":2}'],
    ['a null bottom coordinate', '{"placeId":"cost","text":"a","left":1,"bottom":null}'],
    ['an infinite left coordinate', '{"placeId":"cost","text":"a","left":1e999,"bottom":2}'],
    ['an infinite bottom coordinate', '{"placeId":"cost","text":"a","left":1,"bottom":-1e999}'],
  ])('refuses %s', async (_problem, json) => {
    const relay = watching(TWO)
    relay.fromFrame(FROM_RELAY_ABOUT.selection + json)
    await vi.advanceTimersByTimeAsync(100)
    expect(relay.said()).toEqual([])
  })

  it('turns each run of line breaks and tabs into a space before checking the whole selection', async () => {
    const relay = watching(TWO)
    relay.fromFrame(word('Cost\r\n\n\tamount\t\tper\rweek'))
    await vi.advanceTimersByTimeAsync(100)
    expect(relay.said()).toEqual([word('Cost amount per week')])
    const first = 'x'.repeat(MOST_SELECTION - 2)
    relay.fromFrame(word(first + '\n\t\r\nend'))
    await vi.advanceTimersByTimeAsync(100)
    expect(relay.said()).toHaveLength(1)
    relay.fromFrame(word(first + '\n\t\r\nx'))
    await vi.advanceTimersByTimeAsync(100)
    expect(relay.said().at(-1)).toBe(word(first + ' x'))
  })

  it('takes text only from the active scripted page’s frame', async () => {
    const relay = watching(TWO)
    relay.deliver(word('Cost'))
    relay.deliver(word('Cost'), window)
    await vi.advanceTimersByTimeAsync(100)
    expect(relay.said()).toEqual([])
    relay.fromFrame(word('Cost'))
    relay.frame()?.dispatchEvent(new Event('load'))
    await vi.advanceTimersByTimeAsync(100)
    expect(relay.said()).not.toContain(word('Cost'))
    vi.restoreAllMocks()
    const staticPage = watching(TWO, false)
    staticPage.fromFrame(word('Cost'))
    await vi.advanceTimersByTimeAsync(100)
    expect(staticPage.said()).toEqual([])
  })
})

/** A relay whose page's frame is a stand-in window from its first moment, so that what the relay says to it as the page is drawn is seen. */
function watching(html: string, scripts = true) {
  const guard = { postMessage: vi.fn() }
  vi.spyOn(HTMLIFrameElement.prototype, 'contentWindow', 'get').mockReturnValue(guard as unknown as Window)
  const relay = run()
  relay.deliver(page(html, scripts))
  relay.parent.postMessage.mockClear()
  // The heartbeat goes on beside the boxes: only the words about the page are looked at.
  const said = (): string[] => relay.parent.postMessage.mock.calls.map(([word]) => word as string).filter((word) => word !== FROM_RELAY.beat)
  return { ...relay, guard, said }
}

describe('the boxes of the places', () => {
  afterEach(() => {
    vi.restoreAllMocks()
    vi.useRealTimers()
  })

  it('are asked of the guard once the page is drawn with its scripts, for the listed places, and never of a page with its scripts off or with no place', () => {
    expect(watching(TWO).guard.postMessage.mock.calls).toEqual([[`${TO_GUARD.watch}["cost","option-keep"]`, '*']])
    vi.restoreAllMocks()
    expect(watching(TWO, false).guard.postMessage).not.toHaveBeenCalled()
    vi.restoreAllMocks()
    expect(watching('<p>No place</p>').guard.postMessage).not.toHaveBeenCalled()
  })

  it('are passed on for listed places only, as whole numbers, and nothing of a list wrong in any part', () => {
    const relay = watching(TWO)
    relay.fromFrame(`${FROM_RELAY_ABOUT.boxes}${JSON.stringify([['cost', 10.4, -3.6, 200, 40.5]])}`)
    expect(relay.said()).toEqual([`${FROM_RELAY_ABOUT.boxes}${JSON.stringify([['cost', 10, -4, 200, 41]])}`])
  })

  it('pass on nothing of a list that names a place not listed, a place twice, a number out of bounds or of another kind, or too many', async () => {
    vi.useFakeTimers()
    const relay = watching(TWO)
    for (const bad of [
      [['elsewhere', 1, 2, 3, 4]],
      [['cost', 1, 2, 3, 4], ['cost', 1, 2, 3, 4]],
      [['cost', MOST_EDGE + 1, 2, 3, 4]],
      [['cost', 1, 2, -1, 4]],
      [['cost', 1, 2, 3, -1]],
      [['cost', '1', 2, 3, 4]],
      [['cost', 1, 2, 3]],
      [{ id: 'cost' }],
      // A list that is not an array: an object, with no entries or with entries an array's loop would read.
      {},
      { length: 1, 0: ['cost', 1, 2, 3, 4] },
      Array.from({ length: MOST_PLACES + 1 }, () => ['cost', 1, 2, 3, 4]),
    ]) {
      relay.fromFrame(`${FROM_RELAY_ABOUT.boxes}${JSON.stringify(bad)}`)
      await vi.advanceTimersByTimeAsync(200)
    }
    relay.fromFrame(`${FROM_RELAY_ABOUT.boxes}not json`)
    relay.fromFrame(`${FROM_RELAY_ABOUT.boxes}${JSON.stringify([['cost', Number.MAX_VALUE, 2, 3, 4]])}`)
    relay.fromFrame(`${FROM_RELAY_ABOUT.boxes}[["cost",1e999,2,3,4]]`)
    expect(relay.said()).toEqual([])
  })

  it('are taken from the page’s frame only, and from no page with its scripts off', () => {
    const word = `${FROM_RELAY_ABOUT.boxes}${JSON.stringify([['cost', 1, 2, 3, 4]])}`
    const relay = watching(TWO)
    relay.deliver(word)
    relay.deliver(word, window)
    expect(relay.said()).toEqual([])
    vi.restoreAllMocks()
    const off = watching(TWO, false)
    off.fromFrame(word)
    expect(off.said()).toEqual([])
  })

  it('reach the app at most once every hundred milliseconds, the latest of them', async () => {
    vi.useFakeTimers()
    const relay = watching(TWO)
    const at = (top: number): string => `${FROM_RELAY_ABOUT.boxes}${JSON.stringify([['cost', 0, top, 10, 10]])}`
    for (let top = 0; top < 50; top += 1) relay.fromFrame(at(top))
    expect(relay.said()).toEqual([at(0)])
    await vi.advanceTimersByTimeAsync(99)
    expect(relay.said()).toEqual([at(0)])
    await vi.advanceTimersByTimeAsync(1)
    expect(relay.said()).toEqual([at(0), at(49)])
    await vi.advanceTimersByTimeAsync(500)
    expect(relay.said()).toEqual([at(0), at(49)])
    relay.fromFrame(at(60))
    expect(relay.said()).toEqual([at(0), at(49), at(60)])
  })
})
