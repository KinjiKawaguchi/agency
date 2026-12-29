import { useEffect, useState } from 'react'
import type { Row } from '../../model/unitModel'

const STILL = '(prefers-reduced-motion: reduce)'

/** As long as a row takes to open or close (`--time-change`, units.css). */
export const FOLD_MS = 250

interface Moving {
  unit: string
  isOpening: boolean
}

/** The keys of the rows under a unit's row: those that follow it and stand deeper than it. */
function rowsUnder(rows: readonly Row[], unit: string, keyOf: (row: Row) => string): ReadonlySet<string> {
  const at = rows.findIndex((row) => row.kind === 'unit' && row.id === unit)
  const top = rows[at]
  if (top === undefined) return new Set()
  const next = rows.findIndex((row, index) => index > at && row.depth <= top.depth)
  return new Set(rows.slice(at + 1, next < 0 ? undefined : next).map(keyOf))
}

/**
 * Opening and closing as a move in height. What opens is unfolded at once and its rows grow into place; what closes is folded once its rows have shrunk away. Where
 * stillness is asked for, or cannot be asked, both are done at once.
 */
export function useFoldMotion(toggle: (unit: string) => void) {
  const [moving, setMoving] = useState<Moving | undefined>(undefined)

  useEffect(() => {
    if (moving === undefined) return undefined
    const end = window.setTimeout(() => {
      if (!moving.isOpening) toggle(moving.unit)
      setMoving(undefined)
    }, FOLD_MS)
    return () => window.clearTimeout(end)
  }, [moving, toggle])

  const press = (unit: string, isOpen: boolean): void => {
    // A close that another press cuts short is made at once; a press on the same unit takes it back.
    if (moving !== undefined && !moving.isOpening) {
      if (moving.unit === unit) return setMoving(undefined)
      toggle(moving.unit)
    }
    const isStill = typeof window.matchMedia !== 'function' || window.matchMedia(STILL).matches
    if (isStill) return toggle(unit)
    if (!isOpen) toggle(unit)
    setMoving({ unit, isOpening: !isOpen })
  }

  /** Takes back a close of this unit that is under way: what asks to see the unit keeps it open. */
  const keepOpen = (unit: string): void => {
    if (moving?.unit === unit && !moving.isOpening) setMoving(undefined)
  }

  /** The rows as they are to be drawn: which of them grow, which shrink, and the unit that is closing, whose arrow has turned already. */
  const moves = (rows: readonly Row[], keyOf: (row: Row) => string) => {
    const under = moving === undefined ? new Set<string>() : rowsUnder(rows, moving.unit, keyOf)
    return {
      closing: moving?.isOpening === false ? moving.unit : undefined,
      of: (row: Row): 'come' | 'go' | undefined => (under.has(keyOf(row)) ? (moving?.isOpening === true ? 'come' : 'go') : undefined),
    }
  }

  return { press, keepOpen, moves }
}
