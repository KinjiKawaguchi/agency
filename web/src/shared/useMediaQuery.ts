import { useEffect, useState } from 'react'

const matches = (query: string): boolean => typeof window.matchMedia === 'function' && window.matchMedia(query).matches

/** Whether a media query holds, and when it comes to hold or stops holding (a phone turned on its side). Without media queries (a test) it does not hold. */
export function useMediaQuery(query: string): boolean {
  const [isMatching, setIsMatching] = useState(() => matches(query))
  useEffect(() => {
    if (typeof window.matchMedia !== 'function') return undefined
    const list = window.matchMedia(query)
    const onChange = () => setIsMatching(list.matches)
    onChange()
    list.addEventListener('change', onChange)
    return () => list.removeEventListener('change', onChange)
  }, [query])
  return isMatching
}
