import type { Target } from '../../../../../../../bindings/Target'
import type { KpiInfo, NumberOnDay, Reading, TargetFigure } from '@/api/outcomesApi'
import { DAY_SECONDS } from '../../../model/trends/time'
import type { UnitTargets } from './goalModel'

const DAY_MS = DAY_SECONDS * 1000

/** The whole days from one day to another (`YYYY-MM-DD`); less than 0 for a day that has passed. */
export const daysTo = (day: string, today: string): number => Math.round((Date.parse(`${day}T00:00:00Z`) - Date.parse(`${today}T00:00:00Z`)) / DAY_MS)

/** What a card can say of a piece of finished work: the numbers before and after it, or the day they will be known. */
export type Effect = { before: NumberOnDay; after: NumberOnDay } | { knownOn: string }

/** Nothing when the card can only call the numbers unknown. */
export function effectOf({ state, shippedOn, before, after, readableFrom }: Reading): Effect | undefined {
  if (state === 'ready' && shippedOn !== undefined && before !== undefined && after !== undefined && before.date <= shippedOn && shippedOn < after.date) return { before, after }
  return state === 'tooEarly' && readableFrom !== undefined ? { knownOn: readableFrom } : undefined
}

const workKey = ({ team, epic, kpi }: Reading): string => JSON.stringify([team, epic, kpi])

/** Whether the cards of these figures already say what there is of a piece of work. Work they only call unknown is not told: its reason is said elsewhere. */
export function toldBy(figures: readonly TargetFigure[]): (work: Reading) => boolean {
  const told = new Set(figures.flatMap((figure) => figure.work).filter((work) => effectOf(work) !== undefined).map(workKey))
  return (work) => told.has(workKey(work))
}

/** How far a unit's number has come from the first it gave to its target. */
export interface Reach {
  isMet: boolean
  /** The target's date has passed without it. */
  isLate: boolean
  /** 0 to 1, of the way from the first number to the target. */
  share: number
}

/** Nothing where nothing tells: the unit has no number of its own, or the KPI does not say which way is better. */
export function reachOf(target: Target, figure: Pick<TargetFigure, 'first' | 'latest'>, goodWhen: KpiInfo['goodWhen'], today: string): Reach | undefined {
  const { first, latest } = figure
  if (first === undefined || latest === undefined || (goodWhen !== 'higher' && goodWhen !== 'lower')) return undefined
  const value = Number(target.value)
  const isMet = goodWhen === 'higher' ? latest.value >= value : latest.value <= value
  const way = value - first.value
  const share = isMet ? 1 : way === 0 ? 0 : Math.max(0, Math.min(1, (latest.value - first.value) / way))
  return { isMet, isLate: !isMet && daysTo(target.by, today) < 0, share }
}

/** How many targets are reached, how many have passed their date without it, and how many have no number to judge by. */
export interface Counts {
  met: number
  late: number
  unknown: number
}

/** Nothing when the answer leaves a target out (it is for another version of the definition): a count of some of them would read as one of all. */
export function countsOf(below: readonly UnitTargets[], find: (unit: string, kpi: string) => TargetFigure | undefined, today: string): Counts | undefined {
  const found = below.flatMap((one) => one.targets.map(({ kpi, target }) => ({ kpi, target, figure: find(one.unit.id, kpi.id) })))
  if (found.some((one) => one.figure === undefined)) return undefined
  const reaches = found.map((one) => reachOf(one.target, one.figure as TargetFigure, one.kpi.goodWhen, today))
  return {
    met: reaches.filter((one) => one?.isMet === true).length,
    late: reaches.filter((one) => one?.isLate === true).length,
    // A number whose KPI does not say which way is better is shown on its row and judged neither way: it is not an unknown one.
    unknown: found.filter((one) => one.figure?.latest === undefined).length,
  }
}
