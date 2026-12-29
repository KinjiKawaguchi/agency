const HOUR_MS = 3_600_000

/** The longest range whose hours the node gives (7 days). */
export const MAX_HOURS = 24 * 7

/** The start of each hour of `from` to `until`, oldest first; none when the range is not hours of at most 7 days. */
export function hoursBetween(from: string, until: string): number[] {
  const start = Date.parse(from)
  const end = Date.parse(until)
  if (Number.isNaN(start) || Number.isNaN(end) || end <= start) return []
  const count = Math.round((end - start) / HOUR_MS)
  return count > MAX_HOURS ? [] : Array.from({ length: count }, (_, index) => start + index * HOUR_MS)
}
