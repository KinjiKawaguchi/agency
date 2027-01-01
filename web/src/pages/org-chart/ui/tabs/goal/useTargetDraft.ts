import { useState } from 'react'
import type { Kpi } from '../../../../../../../bindings/Kpi'
import type { Target } from '../../../../../../../bindings/Target'
import { useI18n } from '@/i18n'
import { durationSeconds } from '../../../model/trends/durationText'
import { formatDuration, type DurationUnits } from '../../../model/trends/duration'
import { isCalendarDay, valueProblem } from './targetForm'
import '@/i18n/areas/durationUnits'

/** The entry field uses the duration units accepted by its reader. */
const enteredDuration = (seconds: number, units: DurationUnits): string =>
  seconds < 0 ? `−${formatDuration(-seconds, units)}` : formatDuration(seconds, units)

/**
 * What the owner is writing of a target of a KPI, new or the unit's own: the value and the day as typed, what is wrong with them, and what would be asked of the node.
 * `startDay` is what the day field holds at first.
 */
export function useTargetDraft(kpi: Kpi, own: Target | undefined, startDay: string) {
  const { t } = useI18n()
  const ownText = own === undefined ? '' : kpi.unit === 'seconds' ? enteredDuration(Number(own.value), t.durationUnits) : own.value
  const [value, setValue] = useState(ownText)
  const [day, setDay] = useState(startDay)
  const [isDayTouched, setIsDayTouched] = useState(false)
  const isDuration = kpi.unit === 'seconds'
  // What the definition holds: for a duration, its seconds (the target as it stands when the text was not touched, since the card rounds what it writes).
  const sent = isDuration ? (own !== undefined && value === ownText ? own.value : durationSeconds(value, t.durationUnits)) : value
  const problem = value === '' ? undefined : isDuration ? (sent === undefined ? 'duration' as const : undefined) : valueProblem(value)
  const isDay = isCalendarDay(day)
  const stated = value === '' || problem !== undefined ? undefined : sent
  const input = stated !== undefined && isDay ? { kpi: kpi.id, value: stated, by: day } : undefined
  return {
    value,
    setValue,
    day,
    setDay: (next: string) => {
      setDay(next)
      setIsDayTouched(true)
    },
    isDayInvalid: isDayTouched && !isDay,
    isDuration,
    problem,
    /** The value in the KPI's own unit, once it is written in order; the day has no part in it. */
    stated,
    input,
    isChanged: own === undefined || value !== ownText || day !== own.by,
  }
}

export type TargetDraft = ReturnType<typeof useTargetDraft>
