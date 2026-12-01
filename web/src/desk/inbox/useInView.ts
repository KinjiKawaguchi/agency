import { useEffect, useState, type RefObject } from 'react'

/** An element counts as in view while at least this much of it is: a sliver of its foot left at the edge is no box to decide in. */
const HALF = 0.5

/**
 * Whether an element is in view of a scrolling box (the page when there is none). Where the browser cannot tell (a test), the element counts as in view, so
 * that what is shown for the element being out of view is not shown. The page's own top edge is where its sticky bar ends: an element behind that bar is not in view,
 * or a page that stops short would leave the last of the element under the bar, and neither it nor what stands in for it would be there to touch.
 */
export function useInView(target: RefObject<Element | null>, root: RefObject<Element | null> | undefined): boolean {
  const [isInView, setIsInView] = useState(true)
  useEffect(() => {
    const element = target.current
    if (element === null || typeof IntersectionObserver === 'undefined') return undefined
    const scrollingBox = root?.current ?? null
    const appBar = scrollingBox === null ? document.querySelector<HTMLElement>('.appbar') : null
    const coveredAtTop = appBar === null ? 0 : appBar.offsetHeight
    const watch = new IntersectionObserver((entries) => setIsInView(entries.some((entry) => entry.intersectionRatio >= HALF)), { root: scrollingBox, rootMargin: `-${coveredAtTop}px 0px 0px 0px`, threshold: HALF })
    watch.observe(element)
    return () => watch.disconnect()
  }, [target, root])
  return isInView
}
