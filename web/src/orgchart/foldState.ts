import { useCallback, useEffect, useState } from 'react'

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
  foldAll: () => void
  unfoldAll: () => void
}

/** The units folded on an org's chart, from what the viewer folded before (only units the chart still has), and what they fold now. */
export function useFolding(org: string, foldable: readonly string[]): Folding {
  const [folded, setFolded] = useState<ReadonlySet<string>>(() => remembered(org, new Set(foldable)))
  useEffect(() => {
    try {
      window.localStorage.setItem(keyOf(org), JSON.stringify([...folded]))
    } catch {
      // Nothing to keep it in: it is forgotten with the page.
    }
  }, [org, folded])
  const toggle = useCallback((unit: string) => setFolded((before) => (before.has(unit) ? new Set([...before].filter((id) => id !== unit)) : new Set([...before, unit]))), [])
  const foldAll = useCallback(() => setFolded(new Set(foldable)), [foldable])
  const unfoldAll = useCallback(() => setFolded(new Set()), [])
  return { folded, toggle, foldAll, unfoldAll }
}
