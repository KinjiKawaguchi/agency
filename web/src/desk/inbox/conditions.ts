import type { RequestEntry, SignEntry } from './entries'
import type { ListKind } from './kinds'

export type KindFilter = 'all' | ListKind
export type Sort = 'recent' | 'waiting'

/** What narrows the inbox: the words searched, the places (an org, or one of its teams) and the people who raised requests, the kind, and the order. */
export interface Conditions {
  query: string
  /** Each is an org id (all its teams), or `org/team`. None means every place. */
  places: readonly string[]
  /** Labels of the people who raised requests. None means anyone. */
  froms: readonly string[]
  kind: KindFilter
  sort: Sort
}

export const NO_CONDITIONS: Conditions = { query: '', places: [], froms: [], kind: 'all', sort: 'recent' }

/** The words as they are searched: trimmed and lower-cased; nothing when there is nothing to search. */
export const needleOf = (query: string): string => query.trim().toLowerCase()

/** How many conditions the filter panel holds: the places, the people, and an order other than the usual one. */
export const filterCount = (conditions: Conditions): number => conditions.places.length + conditions.froms.length + (conditions.sort === 'recent' ? 0 : 1)

/** Whether anything narrows the list: words, places, people or a kind (the order does not narrow it). */
export const isNarrowed = (conditions: Conditions): boolean => needleOf(conditions.query) !== '' || conditions.places.length > 0 || conditions.froms.length > 0 || conditions.kind !== 'all'

/** Whether a place condition covers an org's team: the org as a whole, or the team. */
export const isInPlaces = (places: readonly string[], org: string, team: string | undefined): boolean =>
  places.length === 0 || places.includes(org) || (team !== undefined && places.includes(`${org}/${team}`))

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
    isInPlaces(conditions.places, entry.org, entry.team) &&
    (conditions.froms.length === 0 || conditions.froms.includes(entry.raisedBy)) &&
    (needle === '' || haystackOf(entry).includes(needle))
  )
}

/** A change that waits for a signature has no one who raised it, and no team. */
export function matchesSign(entry: SignEntry, description: string, conditions: Conditions): boolean {
  const needle = needleOf(conditions.query)
  return (conditions.kind === 'all' || conditions.kind === 'sign') && conditions.froms.length === 0 && isInPlaces(conditions.places, entry.org, undefined) && (needle === '' || `${description}\n${entry.org}\n${entry.orgLabel}`.toLowerCase().includes(needle))
}

const byRecent = (a: RequestEntry, b: RequestEntry): number => b.lastAt.localeCompare(a.lastAt)

/** The entries in the order asked: the newest post first, or the ones that stop the most members first (and the newest among them). */
export const sortedEntries = (entries: readonly RequestEntry[], sort: Sort): RequestEntry[] =>
  entries.toSorted(sort === 'waiting' ? (a, b) => b.waiting - a.waiting || byRecent(a, b) : byRecent)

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

/** Where a word was found in a post, when it is not in the title: the post's author and a short stretch around the word, newest post first. */
export interface Hit {
  who: string
  /** The stretch cut from the post; it starts and ends where the post does not. */
  text: string
  isCutBefore: boolean
  isCutAfter: boolean
}

const BEFORE = 14
const LENGTH = 56

export function hitOf(entry: RequestEntry, query: string, whoOf: (from: string) => string): Hit | undefined {
  const needle = needleOf(query)
  if (needle === '' || entry.item.request.title.toLowerCase().includes(needle)) return undefined
  const thread = entry.item.request.thread ?? [] /* stand-in-ok(optional): the node leaves the thread out when a request has none, in an answer that has come */
  for (const message of thread.toReversed()) {
    const flat = message.text.replace(/\s+/g, ' ')
    const at = flat.toLowerCase().indexOf(needle)
    if (at < 0) continue
    const start = Math.max(0, at - BEFORE)
    return { who: whoOf(message.from /* shown-ok(passed): handed to `whoOf`, which draws it through the person's label or `printable(` */), text: flat.slice(start, start + LENGTH), isCutBefore: start > 0, isCutAfter: start + LENGTH < flat.length }
  }
  return undefined
}
