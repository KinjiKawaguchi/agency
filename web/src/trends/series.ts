import { DAY_SECONDS } from './time'

const DAY_MS = DAY_SECONDS * 1000

/** The `days` calendar days that end at `last`, oldest first. */
export function daysEnding(last: string, days: number): string[] {
  const end = Date.parse(`${last}T00:00:00Z`)
  return Array.from({ length: days }, (_, index) => new Date(end - (days - 1 - index) * DAY_MS).toISOString().slice(0, 10))
}

/** The smallest of 1, 2, 5 times a power of ten that is at least `value`; 1 for nothing, so an empty chart still has an axis. */
export function niceMax(value: number): number {
  if (!(value > 0)) return 1
  const magnitude = 10 ** Math.floor(Math.log10(value))
  const step = [1, 2, 5, 10].find((candidate) => candidate * magnitude >= value) ?? 10
  return step * magnitude
}

/** Where a day sits across the plot, from 0 at the first to 1 at the last. */
export const positionOf = (index: number, count: number): number => (count > 1 ? index / (count - 1) : 0.5)
