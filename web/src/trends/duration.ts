import { DAY_SECONDS, HOUR_SECONDS, MINUTE_SECONDS } from './time'
import type { DurationUnits } from './formatDuration'

export { formatDuration, type DurationUnits } from './formatDuration'

/** The one unit (minutes, hours, or days) that an axis up to `most` seconds is written in, and how many seconds it has. */
export function durationUnitOf(most: number, units: DurationUnits): { size: number; label: string } {
  if (most < HOUR_SECONDS) return { size: MINUTE_SECONDS, label: units.minute }
  return most <= 2 * DAY_SECONDS ? { size: HOUR_SECONDS, label: units.hour } : { size: DAY_SECONDS, label: units.day }
}
