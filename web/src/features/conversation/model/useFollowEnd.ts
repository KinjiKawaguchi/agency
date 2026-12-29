import { useEffect, useRef, useState, type RefObject } from 'react'
import { scrollerOf, toEnd, useScrollToEnd } from './useScrollToEnd'

/** How far above the end, in px, the owner is still taken to be reading the newest entry. */
const NEAR_PX = 120

interface Thread {
  /** How many entries there are, and how many of them are the owner's own. */
  total: number
  own: number
  isReady: boolean
}

/** Whether the owner has scrolled up from the end, as their scrolling says: what grows under them does not say it. */
function useIsAway(content: RefObject<HTMLElement | null>): { isAway: boolean; away: RefObject<boolean> } {
  const away = useRef(false)
  const [isAway, setIsAway] = useState(false)
  useEffect(() => {
    const onScroll = (): void => {
      if (content.current === null) return
      const scroller = scrollerOf(content.current)
      away.current = scroller.scrollHeight - scroller.scrollTop - scroller.clientHeight > NEAR_PX
      setIsAway(away.current)
    }
    // Captured, since the pane of a wide screen scrolls by itself and its scrolling does not bubble.
    document.addEventListener('scroll', onScroll, { capture: true, passive: true })
    return () => document.removeEventListener('scroll', onScroll, { capture: true })
  }, [content])
  return { isAway, away }
}

/**
 * The conversation follows its end while the owner is there, and when they write. While they read above, a reply that comes leaves their place alone and is said by the
 * button that takes them to it.
 */
export function useFollowEnd(content: RefObject<HTMLElement | null>, { total, own, isReady }: Thread) {
  const { isAway, away } = useIsAway(content)
  const [hasNew, setHasNew] = useState(false)
  const seen = useRef({ total, own })
  useScrollToEnd(total, isReady, content, () => {
    const before = seen.current
    seen.current = { total, own }
    if (own > before.own || !away.current) return true
    if (total > before.total) setHasNew(true)
    return false
  })
  useEffect(() => {
    if (!isAway) setHasNew(false)
  }, [isAway])
  return { isAway, hasNew, toNewest: () => toEnd(content.current, true) }
}
