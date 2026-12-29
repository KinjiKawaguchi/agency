import { useEffect, useState } from 'react'

/** As long as the line between the list and the page takes to slide (`--time-appear`, units.css). */
export const SLIDE_MS = 350

/**
 * Whether the line between the list and the page is sliding now: for a moment after something is opened or closed, and never at the first draw. Only then does the
 * list's width move by itself; a drag of its edge, and its hiding and showing, are done at once.
 */
export function useSliding(isOpen: boolean): boolean {
  const [last, setLast] = useState({ isOpen, isSliding: false })
  // Set while drawing, so that the new width and the leave to move to it reach the page together.
  if (last.isOpen !== isOpen) setLast({ isOpen, isSliding: true })
  useEffect(() => {
    if (!last.isSliding) return undefined
    const end = window.setTimeout(() => setLast((now) => ({ ...now, isSliding: false })), SLIDE_MS)
    return () => window.clearTimeout(end)
  }, [last])
  return last.isSliding
}
