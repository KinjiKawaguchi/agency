import { useEffect, useState, type ReactNode } from 'react'
import { Fold } from '@/shared/ui/fold'
import { mergedRows, settledRows, type MovingRow } from '../../model/movingRows'

/** How long a line that is gone stays to fold away, in ms: as long as the fold takes (--time-change), and a little for a slow frame. */
const GOING_MS = 300

/** A part of a page that is there only while there is something in it: it grows into its place with the first of it, and folds away with the last. */
export function MovingPart({ isThere, children }: { isThere: boolean; children: ReactNode }) {
  const [isDrawn, setDrawn] = useState(isThere)
  useEffect(() => {
    if (isThere) {
      const frame = requestAnimationFrame(() => setDrawn(true))
      return () => cancelAnimationFrame(frame)
    }
    const timer = window.setTimeout(() => setDrawn(false), GOING_MS)
    return () => window.clearTimeout(timer)
  }, [isThere])
  return isThere || isDrawn ? <Fold isOpen={isThere && isDrawn}>{children}</Fold> : null
}

interface MovingRowsProps<T> {
  className?: string
  label?: string | undefined
  /** A line of another kind, over the others: it neither comes nor goes. */
  before?: ReactNode
  items: readonly T[]
  /** One that is added stands there at once: it was asked for by a press. */
  isStill?: boolean
  /** What tells one item from another; one function for the life of the list. */
  keyOf: (item: T) => string
  children: (item: T) => ReactNode
}

/** The lines of a list: one that is added grows into its place, and one that goes folds away. What the list holds when it is first drawn stands there at once. */
export function MovingRows<T>({ className = 'settings-rows', label, before, items, isStill = false, keyOf, children }: MovingRowsProps<T>) {
  const [shown, setShown] = useState<readonly MovingRow<T>[]>(() => items.map((item) => ({ key: keyOf(item), item, phase: 'here' })))
  const rows = mergedRows(shown, items, keyOf)
  useEffect(() => setShown((now) => mergedRows(now, items, keyOf)), [items, keyOf])
  const isComing = shown.some((row) => row.phase === 'coming')
  const isGoing = shown.some((row) => row.phase === 'going')
  useEffect(() => {
    if (!isComing) return undefined
    // Drawn folded once, so that opening it is seen.
    const frame = requestAnimationFrame(() => setShown((now) => settledRows(now, 'coming')))
    return () => cancelAnimationFrame(frame)
  }, [isComing])
  useEffect(() => {
    if (!isGoing) return undefined
    const timer = window.setTimeout(() => setShown((now) => settledRows(now, 'going')), GOING_MS)
    return () => window.clearTimeout(timer)
  }, [isGoing])
  return (
    <ul className={className} aria-label={label}>
      {before}
      {rows.map(({ key, item, phase }) => (
        <li key={key} aria-hidden={phase === 'going' || undefined}>
          <Fold isOpen={phase === 'here' || (isStill && phase === 'coming')}>{children(item)}</Fold>
        </li>
      ))}
    </ul>
  )
}
