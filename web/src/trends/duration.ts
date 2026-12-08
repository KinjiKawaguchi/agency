import { niceMax } from './series'
import { DAY_SECONDS, HOUR_SECONDS, MINUTE_SECONDS } from './time'
import { tidy, type DurationUnits } from './formatDuration'

export { formatDuration, type DurationUnits } from './formatDuration'

export interface DurationAxis {
  /** The top of the axis, in seconds. */
  max: number
  format: (seconds: number) => string
}

/** An axis for spans: its top is a round number of one unit (minutes, hours, or days), and every tick is written in that unit. */
export function durationAxis(maxSeconds: number, units: DurationUnits): DurationAxis {
  const unit = maxSeconds < HOUR_SECONDS ? { size: MINUTE_SECONDS, label: units.minute } : maxSeconds <= 2 * DAY_SECONDS ? { size: HOUR_SECONDS, label: units.hour } : { size: DAY_SECONDS, label: units.day }
  const top = niceMax(maxSeconds / unit.size)
  return { max: top * unit.size, format: (seconds) => `${tidy(seconds / unit.size)}${unit.label}` }
}
