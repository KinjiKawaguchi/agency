import { useEffect, useState, type RefObject } from 'react'

/** An element counts as in view while at least this much of it is: a sliver of its foot left at the edge is no box to decide in. */
const HALF = 0.5

/**
 * Whether an element is in view of a scrolling box (the page when there is none). Where the browser cannot tell (a test), the element counts as in view, so
 * that what is shown for the element being out of view is not shown. The page's own bottom edge is where the bar of the main menu starts on a phone: an element behind that bar
 * is not in view, or a page that stops short would leave the last of the element under the bar, and neither it nor what stands in for it would be there to touch.
 */
export function useInView(target: RefObject<Element | null>, root: RefObject<Element | null> | undefined): boolean {
  const [isInView, setIsInView] = useState(true)
  useEffect(() => {
    const element = target.current
    if (element === null || typeof IntersectionObserver === 'undefined') return undefined
    const scrollingBox = root?.current ?? null
    const bar = scrollingBox === null ? document.querySelector<HTMLElement>('[data-slot="sidebar"]') : null
    const coveredAtBottom = bar !== null && getComputedStyle(bar).position === 'fixed' ? bar.offsetHeight : 0
    const watch = new IntersectionObserver((entries) => setIsInView(entries.some((entry) => entry.intersectionRatio >= HALF)), { root: scrollingBox, rootMargin: `0px 0px -${coveredAtBottom}px 0px`, threshold: HALF })
    watch.observe(element)
    return () => watch.disconnect()
  }, [target, root])
  return isInView
}
