import { useEffect, useState, type RefObject } from 'react'

/**
 * Whether an element is in view of a scrolling box (the page when there is none). Where the browser cannot tell (a test), the element counts as in view, so
 * that what is shown for the element being out of view is not shown.
 */
export function useInView(target: RefObject<Element | null>, root: RefObject<Element | null> | undefined): boolean {
  const [isInView, setIsInView] = useState(true)
  useEffect(() => {
    const element = target.current
    if (element === null || typeof IntersectionObserver === 'undefined') return undefined
    const watch = new IntersectionObserver((entries) => setIsInView(entries.some((entry) => entry.isIntersecting)), { root: root?.current ?? null, threshold: 0 })
    watch.observe(element)
    return () => watch.disconnect()
  }, [target, root])
  return isInView
}
