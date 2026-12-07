import { DAY_SECONDS, HOUR_SECONDS, MINUTE_SECONDS } from './time'

export interface DurationUnits {
  minute: string
  hour: string
  day: string
}

/** One decimal under ten, none above, and no trailing ".0": 0.5, 1.2, 12. */
export const tidy = (value: number): string => (value >= 10 ? String(Math.round(value)) : String(Math.round(value * 10) / 10))

/** A span in the unit that reads best: minutes under an hour, hours under two days, days above. */
export function formatDuration(seconds: number, units: DurationUnits): string {
  if (seconds < HOUR_SECONDS) return `${Math.round(seconds / MINUTE_SECONDS)}${units.minute}`
  if (seconds < 2 * DAY_SECONDS) return `${tidy(seconds / HOUR_SECONDS)}${units.hour}`
  return `${tidy(seconds / DAY_SECONDS)}${units.day}`
}
