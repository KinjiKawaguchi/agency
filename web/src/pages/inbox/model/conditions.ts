import { instantOf } from '@/i18n/instant'
import type { InboxEntry, RequestEntry, SignEntry } from './entries'
import type { ListKind } from './kinds'

export type KindFilter = 'all' | ListKind
/** The orders the list can stand in, the one as given first. */
export const SORTS = ['recent', 'oldest', 'waiting'] as const
export type Sort = (typeof SORTS)[number]

/** Someone who raised requests, in one team: the same name in another team is another one. */
export interface From {
  org: string
  team: string
  name: string
}

export const isSameFrom = (a: From, b: From): boolean => a.org === b.org && a.team === b.team && a.name === b.name

/**
 * What narrows the inbox: the words searched, the places (an org, or one of its teams) and the people who raised requests, the kind, and the order. The places and the people are lines of one
 * tree: what any of them covers is listed.
 */
export interface Conditions {
  query: string
  /** Each is an org id (all its teams), or `org/team`. */
  places: readonly string[]
  /** The people who raised requests, each in a team. With no place and no person, everything is listed. */
  froms: readonly From[]
  /** The requests that wait for another member are listed too, in a group of their own. */
  hasOthers: boolean
  kind: KindFilter
  sort: Sort
}

export const NO_CONDITIONS: Conditions = { query: '', places: [], froms: [], hasOthers: false, kind: 'all', sort: 'recent' }

/** The words as they are searched: trimmed and lower-cased; nothing when there is nothing to search. */
export const needleOf = (query: string): string => query.trim().toLowerCase()

/** How many choices the filter holds: the places, the people, and what waits for another member. */
export const filterCount = (conditions: Conditions): number => conditions.places.length + conditions.froms.length + (conditions.hasOthers ? 1 : 0)

/** Whether anything narrows the list: words, places, people or a kind (the order does not narrow it, and what waits for another member adds to it). */
export const isNarrowed = (conditions: Conditions): boolean => needleOf(conditions.query) !== '' || conditions.places.length > 0 || conditions.froms.length > 0 || conditions.kind !== 'all'

/** Whether a line chosen in the filter covers what is asked about: its org, its team, or whoever raised it in that team. What has no team, or does not say who raised it, is not covered by those. */
export const isCovered = ({ places, froms }: Pick<Conditions, 'places' | 'froms'>, { org, team, raisedBy }: { org: string; team?: string; raisedBy?: string }): boolean =>
  (places.length === 0 && froms.length === 0) ||
  places.includes(org) ||
  (team !== undefined && places.includes(`${org}/${team}`)) ||
  (team !== undefined && raisedBy !== undefined && froms.some((from) => isSameFrom(from, { org, team, name: raisedBy })))

/** Everything a request is searched by: what the card shows, the first explanation, the options and every post. */
export function haystackOf(entry: RequestEntry): string {
  const { request } = entry.item
  const thread = request.thread ?? [] /* stand-in-ok(optional): the node leaves the thread out when a request has none, in an answer that has come */
  return [request.title, request.context, request.document ?? '' /* stand-in-ok(optional): a request has a document only when it is a proposal */, entry.org, entry.orgLabel, entry.team, entry.teamLabel, entry.raisedBy, ...request.options.flatMap((option) => [option.text, option.detail ?? '' /* stand-in-ok(optional): an option has a detail only when its author wrote one */]), ...thread.map((message) => message.text)]
    .join('\n')
    .toLowerCase()
}

export function matchesRequest(entry: RequestEntry, conditions: Conditions): boolean {
  const needle = needleOf(conditions.query)
  return (
    (conditions.kind === 'all' || conditions.kind === entry.kind) &&
    isCovered(conditions, entry) &&
    (needle === '' || haystackOf(entry).includes(needle))
  )
}

/** A change that waits for a signature has no one who raised it, and no team: only its org covers it. */
export function matchesSign(entry: SignEntry, description: string, conditions: Conditions): boolean {
  const needle = needleOf(conditions.query)
  return (conditions.kind === 'all' || conditions.kind === 'sign') && isCovered(conditions, { org: entry.org }) && (needle === '' || `${description}\n${entry.org}\n${entry.orgLabel}`.toLowerCase().includes(needle))
}

/** When an entry was last heard of: the last post of a request, or the arrival of a change to sign. */
const heardAtOf = (entry: InboxEntry): string => (entry.type === 'request' ? entry.lastAt : entry.change.receivedAt)
/** A change to sign stops no member that the node names. */
const waitingOf = (entry: InboxEntry): number => (entry.type === 'request' ? entry.waiting : 0)
/** Keep unparseable times last in both directions and use recency to break ties in the waiting count. */
export function sortedEntries<Entry extends InboxEntry>(entries: readonly Entry[], sort: Sort): Entry[] {
  return entries.toSorted((a, b) => {
    if (sort === 'waiting' && waitingOf(a) !== waitingOf(b)) return waitingOf(b) - waitingOf(a)
    const first = instantOf(heardAtOf(a))
    const second = instantOf(heardAtOf(b))
    if (first === undefined || second === undefined) return first === second ? 0 : first === undefined ? 1 : -1
    return sort === 'oldest' ? first - second : second - first
  })
}

/** A text cut into the parts that match the words searched and the rest, for the screen to mark. */
export interface Piece {
  text: string
  isMatch: boolean
}

export function piecesOf(text: string, query: string): Piece[] {
  const needle = needleOf(query)
  if (needle === '') return [{ text, isMatch: false }]
  const lower = text.toLowerCase()
  const pieces: Piece[] = []
  let from = 0
  for (let at = lower.indexOf(needle); at >= 0; at = lower.indexOf(needle, from)) {
    if (at > from) pieces.push({ text: text.slice(from, at), isMatch: false })
    pieces.push({ text: text.slice(at, at + needle.length), isMatch: true })
    from = at + needle.length
  }
  return from < text.length ? [...pieces, { text: text.slice(from), isMatch: false }] : pieces
}

/** Where a word was found, when it is not in the title: the stretch cut from the post, the first explanation, the document or an option. */
export interface Hit {
  source: 'post' | 'explanation' | 'document' | 'option'
  /** Whose post it is, for a post. */
  who: string | undefined
  /** The stretch cut around the word; it starts and ends where the text does not. */
  text: string
  isCutBefore: boolean
  isCutAfter: boolean
}

const BEFORE = 14
const LENGTH = 56

function stretchOf(text: string, needle: string): Pick<Hit, 'text' | 'isCutBefore' | 'isCutAfter'> | undefined {
  const flat = text.replace(/\s+/g, ' ')
  const at = flat.toLowerCase().indexOf(needle)
  if (at < 0) return undefined
  const start = Math.max(0, at - BEFORE)
  return { text: flat.slice(start, start + LENGTH), isCutBefore: start > 0, isCutAfter: start + LENGTH < flat.length }
}

/**
 * Why a request is in the results when the title does not say so: the newest post that has the word, then the first explanation, the document, and the options.
 * The place and whoever raised it are drawn on the card, where the word is marked.
 */
export function hitOf(entry: RequestEntry, query: string, whoOf: (from: string) => string): Hit | undefined {
  const needle = needleOf(query)
  const { request } = entry.item
  if (needle === '' || request.title.toLowerCase().includes(needle)) return undefined
  const thread = request.thread ?? [] /* stand-in-ok(optional): the node leaves the thread out when a request has none, in an answer that has come */
  for (const message of thread.toReversed()) {
    const found = stretchOf(message.text, needle)
    if (found !== undefined) return { source: 'post', who: whoOf(message.from /* shown-ok(passed): handed to `whoOf`, which draws it through the person's label or `printable(` */), ...found }
  }
  const sources: Array<[Hit['source'], string]> = [
    ['explanation', request.context],
    ['document', request.document ?? '' /* stand-in-ok(optional): a request has a document only when it is a proposal */],
    ...request.options.flatMap((option): Array<[Hit['source'], string]> => [['option', option.text], ['option', option.detail ?? '' /* stand-in-ok(optional): an option has a detail only when its author wrote one */]]),
  ]
  for (const [source, text] of sources) {
    const found = stretchOf(text, needle)
    if (found !== undefined) return { source, who: undefined, ...found }
  }
  return undefined
}
