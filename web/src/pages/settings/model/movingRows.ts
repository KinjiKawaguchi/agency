/** A line of a list that moves: it comes, stands there, or goes. */
export interface MovingRow<T> {
  key: string
  item: T
  phase: 'coming' | 'here' | 'going'
}

/** The lines as they are now: the items in their order, new ones as coming, and those that are gone still in their place, after the line they stood under. */
export function mergedRows<T>(shown: readonly MovingRow<T>[], items: readonly T[], keyOf: (item: T) => string): readonly MovingRow<T>[] {
  const phases = new Map(shown.map((row) => [row.key, row.phase]))
  const listed = items.map((item): MovingRow<T> => {
    const phase = phases.get(keyOf(item))
    return { key: keyOf(item), item, phase: phase === undefined ? 'coming' : phase === 'going' ? 'here' : phase }
  })
  const kept = new Set(listed.map((row) => row.key))
  return shown.reduce<readonly MovingRow<T>[]>((rows, row, at) => {
    if (kept.has(row.key)) return rows
    const after = rows.findIndex((one) => one.key === shown[at - 1]?.key) + 1
    return [...rows.slice(0, after), { ...row, phase: 'going' }, ...rows.slice(after)]
  }, listed)
}

/** The lines once a move is over: those that came stand there, and those that went are gone. */
export function settledRows<T>(rows: readonly MovingRow<T>[], over: 'coming' | 'going'): readonly MovingRow<T>[] {
  return over === 'going' ? rows.filter((row) => row.phase !== 'going') : rows.map((row) => (row.phase === 'coming' ? { ...row, phase: 'here' } : row))
}
