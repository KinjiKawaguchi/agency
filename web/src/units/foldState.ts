import { useCallback, useEffect, useMemo, useState } from 'react'

// Which units a viewer folded, kept in this browser for each org as a convenience: the chart reads right without it (everything open), and a
// browser that keeps nothing (a private window, blocked storage) only forgets.
const keyOf = (org: string): string => `agency.orgchart.folded.${org}`

function remembered(org: string, known: ReadonlySet<string>): ReadonlySet<string> {
  try {
    const stored: unknown = JSON.parse(window.localStorage.getItem(keyOf(org)) ?? '[]')
    return new Set(Array.isArray(stored) ? stored.filter((id): id is string => typeof id === 'string' && known.has(id)) : [])
  } catch {
    return new Set()
  }
}

export interface Folding {
  folded: ReadonlySet<string>
  toggle: (unit: string) => void
  /** Opens these units, and leaves the others as they are. */
  unfold: (units: readonly string[]) => void
  foldAll: () => void
  unfoldAll: () => void
}

/** The units folded on an org's chart, from what the viewer folded before (only units the chart still has), and what they fold now. It follows the org: another org starts from what was kept for that one. */
export function useFolding(org: string, foldable: readonly string[]): Folding {
  const known = useMemo(() => new Set(foldable), [foldable])
  // What the viewer has folded in this session, for the org it was folded in; nothing until they fold.
  const [changed, setChanged] = useState<{ org: string; folded: ReadonlySet<string> } | undefined>(undefined)
  const folded = useMemo(() => (changed?.org === org ? changed.folded : remembered(org, known)), [changed, org, known])
  useEffect(() => {
    if (changed?.org !== org) return
    try {
      window.localStorage.setItem(keyOf(org), JSON.stringify([...changed.folded]))
    } catch {
      // Nothing to keep it in: it is forgotten with the page.
    }
  }, [org, changed])
  const toggle = useCallback(
    (unit: string) => setChanged({ org, folded: folded.has(unit) ? new Set([...folded].filter((id) => id !== unit)) : new Set([...folded, unit]) }),
    [org, folded],
  )
  const unfold = useCallback(
    (units: readonly string[]) => {
      if (units.some((id) => folded.has(id))) setChanged({ org, folded: new Set([...folded].filter((id) => !units.includes(id))) })
    },
    [org, folded],
  )
  const foldAll = useCallback(() => setChanged({ org, folded: new Set(foldable) }), [org, foldable])
  const unfoldAll = useCallback(() => setChanged({ org, folded: new Set() }), [org])
  return { folded, toggle, unfold, foldAll, unfoldAll }
}
