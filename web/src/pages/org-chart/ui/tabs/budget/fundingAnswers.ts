import type { FundingCard } from '../../../../../../../bindings/FundingCard'
import type { FundingOverview } from '../../../../../../../bindings/FundingOverview'
import type { NodeFundingEntry } from '../../../../../../../bindings/NodeFundingEntry'
import type { OrgProgress } from '../../../../../../../bindings/OrgProgress'
import type { UsageWindow } from '../../../../../../../bindings/UsageWindow'
import type { WindowForecast } from '../../../../../../../bindings/WindowForecast'
import { printable } from '@/shared/printable'
import { peerText } from '@/shared/peerText'
import { MalformedAnswer } from '@/api/malformedAnswer'

/** Only the progress fields this tab reads; no delivery figure stands in for a budget. */
export type BudgetFunding = Pick<OrgProgress, 'funding' | 'thresholds'>
type Raw = Record<string, unknown>
const object = (value: unknown): Raw => typeof value === 'object' && value !== null && !Array.isArray(value) ? value as Raw : {}
const list = (value: unknown): unknown[] => { if (!Array.isArray(value)) throw new MalformedAnswer('funding list'); return value }
const text = (value: unknown): string => { if (typeof value !== 'string' || value === '') throw new MalformedAnswer('funding text'); return printable(value) }
const number = (value: unknown, max: number): number => {
  if (typeof value !== 'number' || !Number.isInteger(value) || value < 0 || value > max) throw new MalformedAnswer('funding number')
  return value
}
const timestamp = (value: unknown): string => {
  const given = text(value)
  if (!Number.isFinite(Date.parse(given))) throw new MalformedAnswer('funding time')
  return given
}
const distinct = <T,>(values: T[], key: (value: T) => string): T[] => {
  if (new Set(values.map(key)).size !== values.length) throw new MalformedAnswer('funding identity twice')
  return values
}

const STATUSES = ['unused', 'onPace', 'willRunOut'] as const

/** Whether the node says that the window will run out. */
export const reportsRunOut = (window: UsageWindow): boolean => window.forecast?.status === 'willRunOut'

/** The node's word on where a window is going; the status is one of the three it names, and a word it does not know is a malformed answer. */
function forecastOf(value: unknown): WindowForecast {
  const raw = object(value)
  const status = STATUSES.find(one => one === raw.status)
  if (status === undefined) throw new MalformedAnswer('funding forecast status')
  if (raw.hasPace !== undefined && typeof raw.hasPace !== 'boolean') throw new MalformedAnswer('funding forecast pace')
  return {
    projectedAtReset: number(raw.projectedAtReset, 1_000_000),
    status,
    ...(raw.fullAt === undefined ? {} : { fullAt: timestamp(raw.fullAt) }),
    ...(raw.hasPace === undefined ? {} : { hasPace: raw.hasPace }),
  }
}

function windowOf(value: unknown): UsageWindow {
  const raw = object(value)
  if (raw.name !== 'sevenDay' && raw.name !== 'fiveHour') throw new MalformedAnswer('funding window')
  const lengthHours = raw.name === 'sevenDay' ? 168 : 5
  if (raw.lengthHours !== lengthHours) throw new MalformedAnswer('funding window length')
  const forecast = raw.forecast === undefined ? {} : { forecast: forecastOf(raw.forecast) }
  return { name: raw.name, lengthHours, utilization: number(raw.utilization, 1000), resetsAt: timestamp(raw.resetsAt), ...forecast }
}

function sourceOf(value: unknown): FundingCard {
  const raw = object(value)
  if (raw.kind !== 'subscription' && raw.kind !== 'apiKey') throw new MalformedAnswer('funding kind')
  return {
    id: text(raw.id), label: text(raw.label), kind: raw.kind,
    windows: distinct(list(raw.windows).map(windowOf), one => one.name),
    ...(raw.readAt === undefined ? {} : { readAt: timestamp(raw.readAt) }),
    sameAs: list(raw.sameAs).map(value => { const one = object(value); return { origin: text(one.origin), source: text(one.source) } }),
  }
}

function nodeOf(value: unknown): NodeFundingEntry {
  const raw = object(value)
  const node = object(raw.node)
  if (typeof raw.isHome !== 'boolean') throw new MalformedAnswer('funding home')
  const base = { node: { origin: text(node.origin), label: text(node.label) }, isHome: raw.isHome }
  switch (raw.state) {
    case 'read': return { ...base, state: 'read', sources: distinct(list(raw.sources).map(sourceOf), one => one.id) }
    case 'notShown': return { ...base, state: 'notShown' }
    case 'notOffered': return { ...base, state: 'notOffered', release: text(raw.release) }
    case 'unreachable': return { ...base, state: 'unreachable', reason: peerText(text(raw.reason)) }
    default: throw new MalformedAnswer('funding state')
  }
}

export function readFunding(value: unknown): FundingOverview {
  const nodes = distinct(list(object(value).nodes).map(nodeOf), one => one.node.origin)
  if (nodes.filter(one => one.isHome).length !== 1) throw new MalformedAnswer('funding home count')
  return { nodes }
}

export function readBudgetFunding(value: unknown): BudgetFunding {
  const raw = object(value)
  return {
    funding: readFunding(raw.funding),
    thresholds: distinct(list(raw.thresholds).map(value => {
      const one = object(value)
      if (one.sevenDayThreshold === 0) throw new MalformedAnswer('funding threshold')
      return { source: text(one.source), sevenDayThreshold: number(one.sevenDayThreshold, 100) }
    }), one => one.source),
  }
}
