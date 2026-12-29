import { useLayoutEffect, useMemo, useRef, useState, type RefObject } from 'react'
import type { OrgChart } from '@/api/clientApi'
import type { Narrowed, UnitTree } from '../../model/unitModel'
import { narrowTree, searchTree } from './unitSearch'

export interface TreeSearching {
  query: string
  setQuery: (query: string) => void
  /** What the words leave of the tree; nothing while there are none, and the tree is whole. */
  narrowed: Narrowed | undefined
}

/** The words of the search over a tree, and what they leave of it. The whole tree comes back scrolled as it was before the first word. */
export function useTreeSearch(chart: OrgChart, tree: UnitTree, scroller: RefObject<HTMLElement | null>): TreeSearching {
  const [query, setTyped] = useState('') // stand-in-ok(device): what the viewer has typed so far
  const narrowed = useMemo(() => (query.trim() === '' ? undefined : narrowTree(tree, searchTree(chart, tree, query))), [chart, tree, query])
  const scrolled = useRef(0)
  const setQuery = (next: string): void => {
    if (query.trim() === '' && next.trim() !== '' && scroller.current !== null) scrolled.current = scroller.current.scrollTop
    setTyped(next)
  }
  const isWhole = narrowed === undefined
  useLayoutEffect(() => {
    if (isWhole && scroller.current !== null) scroller.current.scrollTop = scrolled.current
  }, [isWhole, scroller])
  return { query, setQuery, narrowed }
}
