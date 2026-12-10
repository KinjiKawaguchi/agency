// What the page's relay (public/frame/page.js) and the app say to each other: one word each way for everything but the page itself, which goes once as one JSON text. The relay is plain script served
// as it is, so its copy of these words is pinned to this one by a test.

/** The page that draws a request's page, as the node serves it (docs/protocol.md, "Request pages"); the extension is part of the path. */
export const RELAY_PATH = '/frame/page.html'

/** The words the relay says to the app, and the only ones the app takes from it. */
export const FROM_RELAY = {
  ready: 'agency-page-ready',
  probeDone: 'agency-page-probe-done',
  drawn: 'agency-page-drawn',
  beat: 'agency-page-beat',
  moved: 'agency-page-moved',
} as const

/** What the app sends the relay: first to keep its thread busy, then, once, the page. */
export type ToRelay =
  | { kind: 'probe' }
  | { kind: 'page'; html: string; fallback: string; scripts: boolean; libraries: ReadonlyArray<{ url: string; kind: 'script' | 'style'; text: string }> }
