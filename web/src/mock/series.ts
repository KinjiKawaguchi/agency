const DAY_MS = 86_400_000

/** The `days` calendar days that end at `last`, oldest first. */
export function daysEnding(last: string, days: number): string[] {
  const end = Date.parse(`${last}T00:00:00Z`)
  return Array.from({ length: days }, (_, index) => new Date(end - (days - 1 - index) * DAY_MS).toISOString().slice(0, 10))
}
