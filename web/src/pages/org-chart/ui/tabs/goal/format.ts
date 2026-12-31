import { formatDuration, type DurationUnits } from '../../../model/trends/duration'
import type { KpiInfo } from '@/api/outcomesApi'
import type { Locale } from '@/i18n/locale'
import type { Formatters } from '@/i18n/format'
import { MINUTE_SECONDS } from '../../../model/trends/time'

/** A goal's deadline names the year only when it differs from the reader's local calendar year. */
export function formatGoalDeadline(date: string, fmt: Formatters): string {
  return date.startsWith(`${new Date().getFullYear()}-`) ? fmt.shortDate(date) : fmt.calendarDate(date)
}

/** Seconds on the card or the axis, with up to the six decimal places the node stores. */
export function formatKpiSeconds(value: number, locale: Locale): string {
  const number = new Intl.NumberFormat(locale, { maximumFractionDigits: 6 }).format(Math.abs(value))
  return `${value < 0 ? '−' : ''}${number}${locale === 'ja' ? '秒' : 's'}`
}

/**
 * A KPI's number in its own unit, as the node has it: money in its own ISO 4217 currency with that currency's decimals (and
 * never converted), a percent as a number of percent (41.5 is 41.5%, and 120 or -3 are shown as they are, never clipped),
 * a ratio as a multiple (1.5 is 1.5×), a count as a plain number, and seconds as a duration. A unit this client does not
 * know, or a currency code that is not one, is shown as a plain number, with the code beside it.
 */
export function formatKpiValue(value: number, kpi: KpiInfo, locale: Locale, units: DurationUnits): string {
  const plain = (maximumFractionDigits: number): string => new Intl.NumberFormat(locale, { maximumFractionDigits }).format(value)
  switch (kpi.unit) {
    case 'money': {
      if (kpi.currency === undefined) return plain(2)
      try {
        return new Intl.NumberFormat(locale, { style: 'currency', currency: kpi.currency }).format(value)
      } catch {
        return `${plain(2)} ${kpi.currency}`
      }
    }
    case 'percent':
      return `${plain(2)}%`
    case 'ratio':
      return `${plain(2)}×`
    case 'seconds':
      // A duration is read as a span: its sign is kept, its unit chosen by its size.
      return value < 0 ? `−${formatDuration(-value, units)}` : formatDuration(value, units)
    case 'count':
    case 'unknown':
      return plain(2)
  }
}

/** Goal readings under a minute use seconds to show differences within the minute. */
export const formatGoalValue: typeof formatKpiValue = (value, kpi, locale, units) =>
  kpi.unit === 'seconds' && Math.abs(value) < MINUTE_SECONDS ? formatKpiSeconds(value, locale) : formatKpiValue(value, kpi, locale, units)

/** The same for the ticks of an axis, where room is short: money and counts in the short form of the language (¥2M, 1.2K). A tick is a round number, and is written whole. */
export function formatKpiAxis(value: number, kpi: KpiInfo, locale: Locale, units: DurationUnits): string {
  if (kpi.unit === 'money' && kpi.currency !== undefined) {
    try {
      return new Intl.NumberFormat(locale, { style: 'currency', currency: kpi.currency, notation: 'compact', maximumFractionDigits: 6 }).format(value)
    } catch {
      return formatKpiValue(value, kpi, locale, units)
    }
  }
  if (kpi.unit === 'count' || kpi.unit === 'unknown') return new Intl.NumberFormat(locale, { notation: 'compact', maximumFractionDigits: 6 }).format(value)
  return formatKpiValue(value, kpi, locale, units)
}

/** Whether a change is written as 0 in the unit (a yen, or a percent to two decimals, rounds it away): it is then no movement. */
export const isWrittenAsZero = (change: number, kpi: KpiInfo, locale: Locale, units: DurationUnits): boolean => isZero(formatGoalChangeSize(change, kpi, locale, units))

/** How large a change is, in the KPI's own unit and without its direction: 4 points (of a percent), 3, 1.2×. For a sentence that says the direction in words. */
export function formatKpiChangeSize(change: number, kpi: KpiInfo, locale: Locale, units: DurationUnits): string {
  // The change of a percent KPI is a number of points, not a percent of a percent.
  return kpi.unit === 'percent' ? `${new Intl.NumberFormat(locale, { maximumFractionDigits: 2 }).format(Math.abs(change))}${locale === 'ja' ? 'ポイント' : ' points'}` : formatKpiValue(Math.abs(change), kpi, locale, units)
}

export const formatGoalChangeSize: typeof formatKpiChangeSize = (change, kpi, locale, units) =>
  kpi.unit === 'seconds' ? formatGoalValue(Math.abs(change), kpi, locale, units) : formatKpiChangeSize(change, kpi, locale, units)

const isZero = (text: string): boolean => !/[1-9]/.test(text.replace(/ポイント|points/, ''))

/** A change that rounds to zero has no direction. */
const signedChange = (change: number, shown: string): string => `${isZero(shown) ? '' : change > 0 ? '+' : '−'}${shown}`

/** A change in the KPI's own unit, with its sign: +4 points (of a percent), −3, +1.2×. */
export function formatKpiChange(change: number, kpi: KpiInfo, locale: Locale, units: DurationUnits): string {
  return signedChange(change, formatKpiChangeSize(change, kpi, locale, units))
}

export const formatGoalChange: typeof formatKpiChange = (change, kpi, locale, units) =>
  signedChange(change, formatGoalChangeSize(change, kpi, locale, units))
