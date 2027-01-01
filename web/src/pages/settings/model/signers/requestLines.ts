import type { DeviceRequest } from '@/api/clientApi'

/** A line of the list. One whose request went while another was open keeps its place until that one is closed, so that no other line comes under the finger. */
export interface RequestLine {
  request: DeviceRequest
  isGone: boolean
}

/** What the page shows of the devices that ask to be added: one of them alone stands there whole, and several are a list of which one at a time is open. */
export interface RequestLines {
  /**
   * Once there was a list it stays one while anybody waits, and one that comes as the one that stood alone goes is a list of one line: a card never stands by itself where another one
   * was, with its approval under the finger that pressed that one.
   */
  isList: boolean
  /** The one whose card stands there. */
  opened: string | undefined
  /** The ones that were open and still wait: each keeps its card, with an approval on its way, its answer or its error. */
  kept: readonly string[]
  /** The one that was open when its request went, and the line the keyboard goes on to from it: the next one, or the one before where it was the last. */
  went: { key: string; next: string | undefined } | undefined
  lines: readonly RequestLine[]
}

export const NO_LINES: RequestLines = { isList: false, opened: undefined, kept: [], went: undefined, lines: [] }

export const requestKey = (request: DeviceRequest): string => request.publicKey

/** When it asked; one whose time cannot be read is the oldest. */
function askedAt(request: DeviceRequest): number {
  const at = Date.parse(request.requestedAt)
  return Number.isNaN(at) ? 0 : at
}

const withOne = (keys: readonly string[], key: string): readonly string[] => (keys.includes(key) ? keys : [...keys, key])

const newestFirst = (requests: readonly DeviceRequest[]): RequestLine[] =>
  requests.toSorted((one, other) => askedAt(other) - askedAt(one)).map((request) => ({ request, isGone: false }))

/** The lines where they stand, with what is known of each now; those that came are under them. */
function inPlace(lines: readonly RequestLine[], requests: readonly DeviceRequest[]): RequestLine[] {
  const waiting = new Map(requests.map((request) => [requestKey(request), request]))
  const standing = lines.map((line): RequestLine => {
    const request = waiting.get(requestKey(line.request))
    return request === undefined ? { ...line, isGone: true } : { request, isGone: false }
  })
  return [...standing, ...newestFirst(requests.filter((request) => !lines.some((line) => requestKey(line.request) === requestKey(request))))]
}

function nextAfter(key: string, lines: readonly RequestLine[], isWaiting: (key: string) => boolean): string | undefined {
  const keys = lines.map((line) => requestKey(line.request))
  const at = keys.indexOf(key)
  return keys.slice(at + 1).find(isWaiting) ?? keys.slice(0, at).findLast(isWaiting)
}

function wentFrom({ opened, lines, went }: RequestLines, isWaiting: (key: string) => boolean): RequestLines['went'] {
  if (opened !== undefined && !isWaiting(opened)) return { key: opened, next: nextAfter(opened, lines, isWaiting) }
  // One that asks anew is a new request.
  return went !== undefined && isWaiting(went.key) ? undefined : went
}

/** The lines after the node's list was read again. */
export function followed(now: RequestLines, requests: readonly DeviceRequest[]): RequestLines {
  const waiting = new Set(requests.map(requestKey))
  const isWaiting = (key: string): boolean => waiting.has(key)
  const isStanding = now.lines.some((line) => isWaiting(requestKey(line.request)))
  const isList = requests.length > 1 || (now.lines.length > 0 && (now.isList || !isStanding))
  const alone = isList ? undefined : requests[0]
  const still = now.opened !== undefined && isWaiting(now.opened) ? now.opened : undefined
  const opened = alone === undefined ? still : requestKey(alone)
  const kept = now.kept.filter(isWaiting)
  return {
    isList,
    opened,
    kept: opened === undefined ? kept : withOne(kept, opened),
    went: wentFrom(now, isWaiting),
    lines: opened === undefined ? newestFirst(requests) : inPlace(now.lines, requests),
  }
}

/** The lines after one was pressed: it opens and the open one closes, or it closes if it was the open one. */
export function pressed(now: RequestLines, key: string): RequestLines {
  if (now.opened === key) return { ...now, opened: undefined, went: undefined, lines: newestFirst(now.lines.filter((line) => !line.isGone).map((line) => line.request)) }
  if (!now.lines.some((line) => requestKey(line.request) === key && !line.isGone)) return now
  return { ...now, opened: key, went: undefined, kept: withOne(now.kept, key) }
}
