import type { MergedCounts } from '../../../../../../bindings/MergedCounts'
import { MalformedAnswer } from '../../../../api/malformedAnswer'
import { printable } from '../../../../shared/printable'
import { peerText } from '../../../../shared/peerText'
import { readReasonCode } from '../../../../shared/reasonCode'
import type { ReasonCode } from '../../../../api/clientApi'

/** What the status tab draws of `GET /api/orgs/{org}/progress`: the delivery numbers, never the funding (the budget tab reads that part). */
export interface OrgProgressRead {
  days: number
  /** The first and last day of the period, as the node gives them. */
  firstDay: string
  lastDay: string
  /** Pull requests merged, reverts not included (the node keeps them apart). */
  merged: number
  reverts: number
  byDay: readonly { date: string; merged: number }[]
  /** `costUsd` is left out for a team whose cost is not known: that is not a cost of 0. */
  byTeam: readonly { team: string; merged: number; costUsd?: number }[]
  members: readonly { team: string; waitingSeconds: number }[]
  membersBusy: number
  /** Left out when no team's cost is known: that is not a cost of 0. */
  costUsd?: number
  /** Left out when no member had busy or idle time. */
  utilization?: number
  /** `code` is the node's reason as a code, when it gave one (docs/protocol.md, "Reason codes"). */
  unavailable: readonly { team: string; reason: string; code?: ReasonCode }[]
}

type Raw = Record<string, unknown>
const object = (value: unknown): Raw => {
  if (typeof value !== 'object' || value === null || Array.isArray(value)) throw new MalformedAnswer('progress object')
  return value as Raw
}
const list = (value: unknown): unknown[] => {
  if (!Array.isArray(value)) throw new MalformedAnswer('progress list')
  return value
}
const text = (value: unknown): string => {
  if (typeof value !== 'string' || value === '') throw new MalformedAnswer('progress text')
  return printable(value)
}
const count = (value: unknown): number => {
  if (typeof value !== 'number' || !Number.isSafeInteger(value) || value < 0) throw new MalformedAnswer('progress count')
  return value
}
const amount = (value: unknown): number => {
  if (typeof value !== 'number' || !Number.isFinite(value) || value < 0) throw new MalformedAnswer('progress amount')
  return value
}
const day = (value: unknown): string => {
  const given = text(value)
  if (!/^\d{4}-\d{2}-\d{2}$/.test(given) || !Number.isFinite(Date.parse(given))) throw new MalformedAnswer('progress date')
  return given
}
const TYPES: readonly (keyof MergedCounts)[] = ['feat', 'fix', 'refactor', 'docs', 'test', 'chore', 'other']
const mergedOf = (value: unknown): number => {
  const raw = object(value)
  return TYPES.reduce((sum, type) => sum + count(raw[type]), 0)
}
const distinct = <T,>(values: T[], key: (value: T) => string): T[] => {
  if (new Set(values.map(key)).size !== values.length) throw new MalformedAnswer('progress identity twice')
  return values
}

export function readOrgProgress(value: unknown): OrgProgressRead {
  const raw = object(value)
  const ratios = object(raw.ratios)
  const utilization = ratios.utilization === undefined ? undefined : amount(ratios.utilization)
  if (utilization !== undefined && utilization > 1) throw new MalformedAnswer('progress utilization')
  return {
    days: count(raw.days),
    firstDay: day(raw['from']),
    lastDay: day(raw['until']),
    merged: mergedOf(raw.merged),
    reverts: count(raw.reverts),
    byDay: distinct(list(raw.byDay).map((one) => ({ date: day(object(one).date), merged: mergedOf(object(one).merged) })), (one) => one.date),
    byTeam: distinct(list(raw.byTeam).map((one) => {
      const team = object(one)
      return { team: text(team.team), merged: mergedOf(team.merged), ...(team.costUsd === undefined ? {} : { costUsd: amount(team.costUsd) }) }
    }), (one) => one.team),
    members: list(raw.members).map((one) => ({ team: text(object(one).team), waitingSeconds: count(object(one).waitingSeconds) })),
    membersBusy: count(raw.membersBusy),
    ...(raw.costUsd === undefined ? {} : { costUsd: amount(raw.costUsd) }),
    ...(utilization === undefined ? {} : { utilization }),
    unavailable: distinct(list(raw.unavailable).map((one) => {
      const code = readReasonCode(object(one).code)
      return { team: text(object(one).team), reason: peerText(text(object(one).reason)), ...(code === undefined ? {} : { code }) }
    }), (one) => one.team),
  }
}
