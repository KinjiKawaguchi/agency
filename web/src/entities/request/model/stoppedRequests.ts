import { keptKey } from '@/outbox/hiddenKeys'
import type { OutboxEntry } from '@/outbox/entry'
import type { Teams } from '@/entities/team/@x/request'
import { isFailedAnswer, type FailedAnswer } from './failedAnswer'
import { openItems, type DeskItem } from './items'

export interface StoppedRequests {
  rows: readonly DeskItem[]
  backed: ReadonlyMap<string, FailedAnswer>
  disclosures: readonly FailedAnswer[]
  isUnknown: boolean
}

type ReadTeams = Pick<Teams, 'me' | 'reported'>

const NO_BACKED: ReadonlyMap<string, FailedAnswer> = new Map()

function knowsAbsence({ me, reported }: ReadTeams, answer: FailedAnswer): boolean {
  if (me === undefined) return false
  const snapshot = reported.find(({ view }) => view.org === answer.org && view.team === answer.team)
  if (snapshot === undefined) return me.orgs.find((org) => org.id === answer.org)?.teams.some((team) => team.id === answer.team) !== true
  const { source } = snapshot
  return source.kind === 'local' || (source.fetchedAt !== undefined && source.error === undefined && source.errorCode === undefined)
}

/** Words sent to a request with choices are a comment and leave that request actionable. */
const isComment = (answer: FailedAnswer, item: DeskItem): boolean => item.request.options.length > 0 && keptKey(answer) !== item.key

type Stopped = { kind: 'request' | 'comment' | 'gone'; answer: FailedAnswer } | { kind: 'unknown' }

function placeOf(read: ReadTeams, items: ReadonlyMap<string, DeskItem>, answer: FailedAnswer): Stopped {
  const item = items.get(answer.itemKey)
  if (item !== undefined) return { kind: isComment(answer, item) ? 'comment' : 'request', answer }
  return knowsAbsence(read, answer) ? { kind: 'gone', answer } : { kind: 'unknown' }
}

/** Retained requests have their original place and metadata in the display. The action list still uses the filtered teams. */
export function stoppedRequestsOf(read: ReadTeams, items: readonly DeskItem[], entries: readonly OutboxEntry[]): StoppedRequests {
  const failed = entries.filter(isFailedAnswer)
  if (failed.length === 0) return { rows: items, backed: NO_BACKED, disclosures: [], isUnknown: false }
  const reported = openItems(read.reported)
  const byKey = new Map(reported.map((item) => [item.key, item]))
  const places = failed.map((answer) => placeOf(read, byKey, answer))
  const backed = new Map(places.flatMap((place) => place.kind === 'request' ? [[place.answer.itemKey, place.answer] as const] : []))
  const gone = new Map(places.flatMap((place) => place.kind === 'gone' ? [[place.answer.itemKey, place.answer] as const] : []))
  const comments = places.flatMap((place) => place.kind === 'comment' ? [place.answer] : [])
  const keys = new Set(items.map((item) => item.key))
  return {
    rows: backed.size === 0 ? items : [...byKey.values()].filter((item) => keys.has(item.key) || backed.has(item.key)),
    backed,
    disclosures: [...gone.values(), ...comments],
    isUnknown: places.some((place) => place.kind === 'unknown'),
  }
}
