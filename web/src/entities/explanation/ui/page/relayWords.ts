// What the page's relay (public/frame/page.js) and the app say to each other: one word each way for everything but the page and the places, which go as one JSON text, and the words that are about
// one thing (a place, an option), which are followed by it. The relay is plain script served as it is, so its copy of these words is pinned to this one by a test.

/** The page that draws a request's page, as the node serves it (docs/protocol.md, "Request pages"); the extension is part of the path. */
export const RELAY_PATH = '/frame/page.html'

/** The words the relay says to the app, and the only bare ones the app takes from it. */
export const FROM_RELAY = {
  ready: 'agency-page-ready',
  probeDone: 'agency-page-probe-done',
  drawn: 'agency-page-drawn',
  beat: 'agency-page-beat',
  moved: 'agency-page-moved',
  pickEnded: 'agency-page-pick-ended',
} as const

/** The words the relay says about one thing, each followed by it: the places as JSON, the id of the place the owner picked in the page, the option the page recommends, and the places' boxes as JSON. */
export const FROM_RELAY_ABOUT = {
  places: 'agency-page-places ',
  boxes: 'agency-page-boxes ',
  picked: 'agency-page-picked ',
  recommends: 'agency-page-recommends ',
} as const

/** What the relay says to the guard in the page's frame, besides its ping: start picking (with the places' ids as JSON), stop, show a place, and watch where the places are (with their ids as JSON). */
export const TO_GUARD = {
  watch: 'agency-page-watch ',
  pick: 'agency-page-pick ',
  pickEnd: 'agency-page-pick-end',
  show: 'agency-page-show ',
} as const

/** What the app sends the relay: first to keep its thread busy, then, once, the page; once it is drawn with its scripts, a pick to start or end, and a place to show. */
export type ToRelay =
  | { kind: 'probe' }
  | { kind: 'page'; html: string; fallback: string; scripts: boolean; libraries: ReadonlyArray<{ url: string; kind: 'script' | 'style'; text: string }> }
  | { kind: 'pick' }
  | { kind: 'pick-end' }
  | { kind: 'show'; place: string }
