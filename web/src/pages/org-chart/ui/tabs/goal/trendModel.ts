import type { KpiInfo } from '@/api/outcomesApi'
import type { Locale } from '@/i18n/locale'
import { durationUnitOf, type DurationUnits } from '../../../model/trends/duration'
import { MINUTE_SECONDS } from '../../../model/trends/time'
import { formatKpiAxis, formatKpiSeconds } from './format'

/** About how many steps an axis has. */
const STEPS = 4

/** Takes away what adding binary fractions leaves behind (0.30000000000000004). */
const rounded = (value: number): number => Number(value.toPrecision(12))

function withoutNoise(value: number, step: number): number {
  const clean = rounded(value)
  return Math.abs(value - clean) < step * 1e-8 ? clean : value
}

/** Use the actual bounds when the scale cannot express distinct round ticks. */
function dataBounds(smallest: number, largest: number): number[] {
  if (smallest !== largest) return [smallest, largest]
  if (largest === 0) return [0, 1]
  return largest > 0 ? [largest / 2, largest] : [smallest, smallest / 2]
}

/**
 * Round numbers (1, 2 or 5 times a power of ten apart) from at or under the smallest to at or over the largest, so that a course that moves little is not drawn as a flat
 * line far above 0. There are always two at least: one number alone has a step above it, and one below where it is not 0. No step is smaller than `least`.
 */
export function ticksOf(smallest: number, largest: number, least = 1e-6): number[] {
  const span = largest - smallest || Math.abs(largest) || 1
  const power = 10 ** Math.floor(Math.log10(span / STEPS))
  const step = Math.max([1, 2, 5, 10].map((one) => one * power).find((one) => span / one <= STEPS) ?? 10 * power, least)
  const from = Math.floor(withoutNoise(smallest / step, 1))
  const to = Math.ceil(withoutNoise(largest / step, 1))
  const first = from === to && from !== 0 ? from - 1 : from
  const last = from === to ? to + 1 : to
  if (!Number.isSafeInteger(first) || !Number.isSafeInteger(last)) return dataBounds(smallest, largest)
  const ticks = Array.from({ length: last - first + 1 }, (_, index) => withoutNoise((first + index) * step, step))
  const distinct = ticks.length >= 2 && ticks.every((tick, index) => Number.isFinite(tick) && (index === 0 || tick > ticks[index - 1]!))
  return distinct ? ticks : dataBounds(smallest, largest)
}

export interface Axis {
  /** From the bottom up. */
  ticks: readonly number[]
  format: (value: number) => string
}

/** The smallest step that reads as one: whole for what is counted whole, and the two decimals that a percent and a ratio are written with. */
function leastStep(values: readonly number[], kpi: KpiInfo): number | undefined {
  if (kpi.unit === 'count' && values.every(Number.isInteger)) return 1
  return kpi.unit === 'percent' || kpi.unit === 'ratio' ? 0.01 : undefined
}

/** The axis of a KPI's numbers, in its own unit. The ticks of a duration are round in the one unit that they are all written in, and what is counted whole has whole ticks. */
export function axisOf(values: readonly number[], kpi: KpiInfo, locale: Locale, units: DurationUnits): Axis {
  const [smallest, largest] = [Math.min(...values), Math.max(...values)]
  if (kpi.unit !== 'seconds') return { ticks: ticksOf(smallest, largest, leastStep(values, kpi)), format: (value) => formatKpiAxis(value, kpi, locale, units) }
  const most = Math.max(Math.abs(smallest), Math.abs(largest))
  if (most < MINUTE_SECONDS) return { ticks: ticksOf(smallest, largest), format: (value) => formatKpiSeconds(value, locale) }
  const { size, label } = durationUnitOf(most, units)
  return { ticks: ticksOf(smallest / size, largest / size).map((tick) => tick * size), format: (value) => `${String(rounded(value / size)).replace('-', '−')}${label}` }
}

const timeOf = (date: string): number => Date.parse(`${date}T00:00:00Z`)

/** Where a day sits between the first and the last, from 0 to 100. A single day is at the end, where the newest number is. */
export function shareOf(date: string, first: string, last: string): number {
  const span = timeOf(last) - timeOf(first)
  return span === 0 ? 100 : ((timeOf(date) - timeOf(first)) / span) * 100
}

/** The first day of each month that begins between two days, the last of them included. */
export function monthsBetween(first: string, last: string): string[] {
  const [year, month] = [Number(first.slice(0, 4)), Number(first.slice(5, 7))]
  const count = (Number(last.slice(0, 4)) - year) * 12 + Number(last.slice(5, 7)) - month
  return Array.from({ length: Math.max(count, 0) }, (_, index) => new Date(Date.UTC(year, month + index, 1)).toISOString().slice(0, 10))
}

/** The number whose day is nearest to a place across the plot (0 to 100). */
export function nearestTo(share: number, shares: readonly number[]): number {
  const distances = shares.map((one) => Math.abs(one - share))
  return distances.indexOf(Math.min(...distances))
}
