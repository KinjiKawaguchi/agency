import type { UsageWindow } from '../api/clientApi'

const HOUR = 3_600_000

/**
 * When the pace so far reaches `percent` of the window, if that comes before the reset: none when it is already reached,
 * when the node did not say the window has a pace (`forecast.hasPace`, which it leaves out for a window with none to tell
 * and for a reading from before the reset), and when the node's projection for the reset stops short of it. The pace and
 * the projection are the node's; only the time at which a straight line from the window's start reaches `percent` is
 * worked out here.
 */
export function reachesAt(reading: UsageWindow, percent: number, now: number): string | undefined {
  const forecast = reading.forecast
  if (forecast?.hasPace !== true || reading.utilization >= percent || forecast.projectedAtReset < percent) return undefined
  const length = reading.lengthHours * HOUR
  const resetsAt = Date.parse(reading.resetsAt)
  const elapsed = Math.min(length, Math.max(0, length - (resetsAt - now)))
  return new Date(resetsAt - length + (elapsed * percent) / reading.utilization).toISOString()
}
