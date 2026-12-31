import { createContext, useLayoutEffect, useRef, useState } from 'react'

/** The part a pane shows alone: a unit of an organization, or the whole of one organization among several. */
export interface Only {
  org: string
  unit: string | undefined
}

/** What is one for all the rows of a pane: the words of its search, the part it shows alone, and the box that scrolls. The whole tree comes back scrolled as it was before the first word. */
export function usePane() {
  const [query, setTyped] = useState('') // stand-in-ok(device): what the viewer has typed so far
  const [only, showOnly] = useState<Only>()
  const scroller = useRef<HTMLDivElement>(null)
  const scrolled = useRef(0)
  const isWhole = query.trim() === ''
  const setQuery = (next: string): void => {
    if (isWhole && next.trim() !== '' && scroller.current !== null) scrolled.current = scroller.current.scrollTop
    setTyped(next)
  }
  useLayoutEffect(() => {
    if (isWhole && scroller.current !== null) scroller.current.scrollTop = scrolled.current
  }, [isWhole])
  return { query, setQuery, only, showOnly, scroller }
}

export type Pane = ReturnType<typeof usePane>

/** Where a pane of several organizations draws what one of them gives it: the button that ends its editing, the way to its part shown alone, and the bar of its draft. */
export type Place = 'button' | 'way' | 'bar'

/** A pane that several organizations stand in, one under the other. */
export interface SharedPane extends Pane {
  /** Whether every organization has been read, or could not be: until then the rows still move. */
  isSettled: boolean
  places: Partial<Readonly<Record<Place, HTMLElement>>>
  nameOf: (org: string) => string | undefined
}

/** The pane that the tree of an organization stands in with others; nothing for one that has its own. */
export const InPane = createContext<SharedPane | undefined>(undefined)
