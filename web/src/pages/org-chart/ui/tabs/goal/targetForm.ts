import type { Kpi } from '../../../../../../../bindings/Kpi'

/** A target's value in the definition's one form: an optional `-`, 1 to 15 integer digits with no leading zero, and an optional `.` with 1 to 6 digits that do not end in `0`; never `-0`. */
const VALUE = /^(?!-0$)-?(?:0|[1-9]\d{0,14})(?:\.\d{0,5}[1-9])?$/

/** What is wrong with a draft of the value: nothing, a figure that ends in a zero after the dot (which has its own hint), or any other form. */
/** The sign a unit is written with beside a figure. */
const SIGNS: ReadonlyMap<string, string> = new Map([['percent', '%'], ['ratio', '×']])

/** The unit a KPI's value is written in, as the definition gives it (for a duration, the hint of how it is written): none for a KPI that gives none (never a guessed one). */
export function valueUnit(kpi: Kpi, durationHint: string): string | undefined {
  if (kpi.unit === 'money') return kpi.currency
  if (kpi.unit === 'seconds') return durationHint
  return SIGNS.get(kpi.unit)
}

export function valueProblem(draft: string): 'trailingZero' | 'form' | undefined {
  if (VALUE.test(draft)) return undefined
  return /^-?\d+\.\d*0$/.test(draft) ? 'trailingZero' : 'form'
}

/** Whether a draft is a calendar day `YYYY-MM-DD` that exists (a past one too: a missed target is still the org's statement). */
export function isCalendarDay(draft: string): boolean {
  // Only a day written `YYYY-MM-DD` is its own date back: a draft of another form, or of a day the calendar has not, is not.
  const time = Date.parse(`${draft}T00:00:00Z`)
  return !Number.isNaN(time) && new Date(time).toISOString().slice(0, 10) === draft
}
