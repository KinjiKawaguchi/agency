const WIDTH = 100
const HEIGHT = 32
const EDGE = 2

/** The course of a number as a small line, a picture beside the number it is about. Nothing for fewer than two values: one has no course. */
export function Spark({ values }: { values: readonly number[] }) {
  if (values.length < 2) return null
  const low = Math.min(...values)
  const range = Math.max(...values) - low
  const height = HEIGHT - 2 * EDGE
  // A number that never moved runs along the middle.
  const yOf = (value: number): number => EDGE + (range === 0 ? height / 2 : height - ((value - low) / range) * height)
  const path = values.map((value, index) => `${index === 0 ? 'M' : 'L'}${((index / (values.length - 1)) * WIDTH).toFixed(2)} ${yOf(value).toFixed(2)}`).join('')
  return (
    <svg className="goal-spark" viewBox={`0 0 ${WIDTH} ${HEIGHT}`} preserveAspectRatio="none" aria-hidden="true">
      <path d={path} />
    </svg>
  )
}
