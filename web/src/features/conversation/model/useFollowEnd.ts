import { useCallback, useEffect, useRef, useState, type RefObject } from 'react'
import { scrollerOf, toEnd, useScrollToEnd } from './useScrollToEnd'

/** How far above the end, in px, the owner is still taken to be reading the newest entry. */
const NEAR_PX = 120

const isFarFromEnd = (scroller: Element): boolean => scroller.scrollHeight - scroller.scrollTop - scroller.clientHeight > NEAR_PX

interface Thread {
  /** Which chat it is: the page stays as it is from one to the next. */
  place: string
  /** How many entries there are, and how many of them are the owner's own. */
  total: number
  own: number
  /** A reply is awaited, which is said under the last entry. */
  isAwaiting: boolean
  isReady: boolean
}

/**
 * Whether the owner has scrolled up from the end, as their scrolling says: what grows under them does not say it, and neither does the page gliding down to the end,
 * which is far from it for a while.
 */
function useIsAway(content: RefObject<HTMLElement | null>, place: string) {
  const away = useRef(false)
  const [isAway, setIsAway] = useState(false)
  const stay = useCallback((): void => {
    away.current = false
    setIsAway(false)
  }, [])
  // Where the page changed around them without their scrolling, how far they are from the end is all there is to go by.
  const judge = useCallback((): void => {
    if (content.current === null) return
    away.current = isFarFromEnd(scrollerOf(content.current))
    setIsAway(away.current)
  }, [content])
  useEffect(() => {
    stay()
    let lastTop = content.current === null ? 0 : scrollerOf(content.current).scrollTop
    const onScroll = (): void => {
      if (content.current === null) return
      const scroller = scrollerOf(content.current)
      const isUp = scroller.scrollTop < lastTop
      lastTop = scroller.scrollTop
      away.current = isFarFromEnd(scroller) && (away.current || isUp)
      setIsAway(away.current)
    }
    // Captured, since the pane of a wide screen scrolls by itself and its scrolling does not bubble.
    document.addEventListener('scroll', onScroll, { capture: true, passive: true })
    return () => document.removeEventListener('scroll', onScroll, { capture: true })
  }, [content, place, stay])
  return { isAway, away, stay, judge }
}

/**
 * The conversation follows its end while the owner is there, and when they write. While they read above, a reply that comes leaves their place alone and is said by the
 * button that takes them to it. Another chat starts at its end.
 */
export function useFollowEnd(content: RefObject<HTMLElement | null>, { place, total, own, isAwaiting, isReady }: Thread) {
  const { isAway, away, stay, judge } = useIsAway(content, place)
  const [newIn, setNewIn] = useState<string>()
  const seen = useRef({ place, total, own })
  const shouldFollow = (): boolean => {
    const before = seen.current
    seen.current = { place, total, own }
    if (before.place !== place || own > before.own || !away.current) {
      // They are taken there, so what comes while the page glides is followed too.
      stay()
      return true
    }
    if (total > before.total) setNewIn(place)
    return false
  }
  useScrollToEnd(`${place} ${total} ${isAwaiting}`, isReady, content, shouldFollow, place, judge)
  useEffect(() => {
    if (!isAway) setNewIn(undefined)
  }, [isAway])
  const toNewest = (): void => {
    // They are on their way there: a reply that comes meanwhile is followed.
    stay()
    toEnd(content.current, true)
  }
  return { isAway, hasNew: newIn === place, toNewest, judge }
}
