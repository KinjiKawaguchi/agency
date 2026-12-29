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

/** x of a day's center, as a share of the plot's width: the same slots as the columns of the other charts. */
export const centerOf = (index: number, count: number): number => ((index + 0.5) / count) * 100

/** The path of a line in a 0-100 box; a missing value starts a new stroke, unless the line is joined over it. */
export function pathOf(values: readonly (number | null)[], max: number, isJoined = false): string {
  let previousWasMissing = true
  return values
    .map((value, index) => {
      if (value === null) {
        previousWasMissing ||= !isJoined
        return ''
      }
      const command = previousWasMissing ? 'M' : 'L'
      previousWasMissing = false
      return `${command}${centerOf(index, values.length).toFixed(2)} ${(100 - Math.min(value / max, 1) * 100).toFixed(2)}`
    })
    .join('')
}
