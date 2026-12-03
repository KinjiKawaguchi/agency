import { useEffect, useState, type RefObject } from 'react'

/**
 * Whether an element is in view, and the page is visible. A browser that cannot say (it has no observer) is taken to show it: what is on the page is on the screen.
 */
export function useOnScreen(target: RefObject<Element | null>): boolean {
  const [isIn, setIsIn] = useState(typeof IntersectionObserver === 'undefined')
  const [isVisible, setIsVisible] = useState(() => document.visibilityState !== 'hidden')
  useEffect(() => {
    const element = target.current
    if (element === null || typeof IntersectionObserver === 'undefined') return undefined
    const observer = new IntersectionObserver((entries) => setIsIn(entries.some((entry) => entry.isIntersecting)))
    observer.observe(element)
    return () => observer.disconnect()
  }, [target])
  useEffect(() => {
    const onChange = (): void => setIsVisible(document.visibilityState !== 'hidden')
    document.addEventListener('visibilitychange', onChange)
    return () => document.removeEventListener('visibilitychange', onChange)
  }, [])
  return isIn && isVisible
}
