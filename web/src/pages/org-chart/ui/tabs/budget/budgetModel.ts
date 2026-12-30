import type { BudgetStatus, ChartUnit, OrgChart } from '@/api/clientApi'
import type { BudgetFunding } from './fundingAnswers'
import type { FundingCard } from '../../../../../../../bindings/FundingCard'
import type { NodeFundingEntry } from '../../../../../../../bindings/NodeFundingEntry'
import { MalformedAnswer } from '@/api/malformedAnswer'
import { treeOf } from '../../../model/unitModel'

export interface TeamBudget { unit: ChartUnit; answer?: BudgetStatus; error?: Error }
export interface Spend { amount?: number; weekStart?: string; unread: readonly ChartUnit[]; differentWeeks?: readonly ChartUnit[] }
export interface Breakdown { unit: ChartUnit; self: boolean; spend: Spend }

/** By how much `amount` is past `budget`, written by `money`: nothing where it is not, or by too little for the money to show. */
export function overBy(amount: number, budget: number, money: (amount: number) => string): string | undefined {
  const over = amount - budget
  return over > 0 && money(over) !== money(0) ? money(over) : undefined
}

/** A unit's budget reads include its own team and every descendant team, never its siblings. */
export function teamsOf(chart: OrgChart, unit: string): ChartUnit[] {
  const tree = treeOf(chart)
  const walk = (id: string, seen: ReadonlySet<string>): ChartUnit[] => {
    const one = tree.units.get(id)
    if (one === undefined || seen.has(id)) return []
    const next = new Set([...seen, id])
    return [...(one.team === undefined ? [] : [one]), ...tree.childrenOf(id).flatMap(child => walk(child, next))]
  }
  return walk(unit, new Set())
}

/** The week most of the teams answered for, which the others differ from; none when two weeks have as many teams, as no week is then the rest's. */
function sharedWeek(weeks: readonly string[]): string | undefined {
  const countOf = (week: string) => weeks.filter(one => one === week).length
  const distinct = [...new Set(weeks)]
  const most = Math.max(...distinct.map(countOf))
  const leaders = distinct.filter(week => countOf(week) === most)
  return leaders.length === 1 ? leaders[0] : undefined
}

/**
 * A partial team's zero is not a reading. Different node weeks cannot be added together: the total is not made, and the
 * teams named are those that answered for another week than the one most teams answered for, or every team that answered
 * when no week has more teams than another.
 */
export function spendOf(readings: readonly TeamBudget[]): Spend {
  const known = readings.filter((one): one is TeamBudget & { answer: BudgetStatus } => one.answer !== undefined && one.answer.team.partial !== true)
  const weeks = known.map(one => one.answer.weekStart)
  const unread = readings.filter(one => one.answer === undefined || one.answer.team.partial === true).map(one => one.unit)
  if (new Set(weeks).size > 1) {
    // With no shared week every answer's week differs from it, so every team that answered is named.
    const shared = sharedWeek(weeks)
    return { unread, differentWeeks: known.filter(one => one.answer.weekStart !== shared).map(one => one.unit) }
  }
  if (known.length === 0) return { unread }
  const amount = known.reduce((sum, one) => sum + one.answer.team.spentUsd, 0)
  if (!Number.isFinite(amount)) throw new MalformedAnswer('unit spend')
  return { amount, weekStart: known[0]!.answer.weekStart, unread }
}

export function breakdownOf(chart: OrgChart, unit: string, readings: readonly TeamBudget[]): Breakdown[] {
  const tree = treeOf(chart)
  const children = tree.childrenOf(unit)
  if (children.length === 0) return []
  const current = tree.units.get(unit)
  const own = readings.filter(one => one.unit.id === unit)
  const ownSpend = spendOf(own)
  const self = current?.team === undefined || ownSpend.amount === undefined || ownSpend.amount <= 0 ? [] : [{ unit: current, self: true, spend: ownSpend }]
  return [...self, ...children.map(id => {
    const ids = new Set(teamsOf(chart, id).map(one => one.id))
    return { unit: tree.units.get(id)!, self: false, spend: spendOf(readings.filter(one => ids.has(one.unit.id))) }
  })]
}

/** What a unit's own team spent this week: still being read, not to be read now, or the amount. */
export type OwnSpend = { state: 'loading' } | { state: 'unread' } | { state: 'read'; amount: number }

/** Nothing where the unit's own team spent nothing, or where the teams answered for different weeks. An answer that did not come, or a part of one, is said, so that the line is not taken for no spend. */
export function ownSpendOf(unit: string, readings: readonly TeamBudget[]): OwnSpend | undefined {
  const own = spendOf(readings.filter(one => one.unit.id === unit))
  if (own.unread.length > 0) return { state: 'unread' }
  if (spendOf(readings).differentWeeks !== undefined || own.amount === undefined || own.amount <= 0) return undefined
  return { state: 'read', amount: own.amount }
}

/** A source id is local to its node; only the home node may use the home threshold array. */
export function thresholdOf(data: BudgetFunding, node: NodeFundingEntry, source: string): number | undefined {
  return node.isHome ? data.thresholds.find(one => one.source === source)?.sevenDayThreshold : undefined
}

export interface SameSubscription { node: string; source: string }

/** The sources a card's node says report the same subscription, named as the overview names them: the other node's
 * label from this node's records, and the source's label when that node's sources were read, else the ids the node
 * gave. It is the node's word, never a fact the screen checks. */
export function sameAsOf(data: BudgetFunding, source: FundingCard): SameSubscription[] {
  return source.sameAs.map(one => {
    const node = data.funding.nodes.find(entry => entry.node.origin === one.origin)
    const other = node?.state === 'read' ? node.sources.find(entry => entry.id === one.source) : undefined
    return { node: node?.node.label ?? one.origin, source: other?.label ?? one.source }
  })
}
