/** The moment a time the node gave is, in milliseconds; none for a string that is not a time, which includes a year past the range a date holds (`Date.parse` gives NaN there; `Intl` throws on it). */
export function instantOf(iso: string): number | undefined {
  const moment = Date.parse(iso)
  return Number.isNaN(moment) ? undefined : moment
}

/** Newest first, and a time that cannot be read after every one that can: never first, and never taken for now. Two that cannot be read stay as they were. */
export function compareNewestFirst(first: string, second: string): number {
  const a = instantOf(first)
  const b = instantOf(second)
  if (a === undefined || b === undefined) return a === b ? 0 : a === undefined ? 1 : -1
  return b - a
}
