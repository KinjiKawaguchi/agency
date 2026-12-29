import { useEffect, useRef, type RefObject } from 'react'

/** How near its end a list still counts as standing there. */
const NEAR_END = 24

interface NewestInView {
  list: RefObject<HTMLDivElement | null>
  /** To be called as the list scrolls. */
  onScroll: () => void
}

/**
 * Keeps the newest comment, which is at the end, in view: the list goes there as it opens, and as a comment comes while it stands there or when that comment is one's own. Whoever reads an
 * older one is left where they are, and so is a list that shows a comment that was asked for (`hasMarked`).
 */
export function useNewestInView(count: number, isNewestMine: boolean, hasMarked: boolean): NewestInView {
  const list = useRef<HTMLDivElement>(null)
  const isAtEnd = useRef(true)
  const seen = useRef<number>(undefined)
  const read = (): void => {
    if (list.current !== null) isAtEnd.current = list.current.scrollHeight - list.current.scrollTop - list.current.clientHeight < NEAR_END
  }
  useEffect(() => {
    if (seen.current === count) return
    const isOpening = seen.current === undefined
    seen.current = count
    if (list.current === null) return
    if (hasMarked) read()
    else if (isOpening || isAtEnd.current || isNewestMine) list.current.scrollTop = list.current.scrollHeight
  }, [count, isNewestMine, hasMarked])
  return { list, onScroll: read }
}
