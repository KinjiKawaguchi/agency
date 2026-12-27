import { useEffect, type RefObject } from 'react'

/** How long after it was taken to the end the page keeps itself there while its content grows (a reply drawn by the Markdown renderer, once its code has come). */
const HOLD_MS = 2000

/** What the owner does with their own hands: from the first of them on, the page is theirs, and is no longer held at the end. */
const BY_HAND = ['wheel', 'touchstart', 'keydown', 'pointerdown'] as const

/**
 * What scrolls the conversation: the nearest box around it that scrolls by itself (the conversation's own pane, on a wide screen), else the page. It is asked each time,
 * since the window can change between wide and narrow while the conversation is open.
 */
function scrollerOf(content: HTMLElement | null): Element {
  for (let at = content?.parentElement; at !== null && at !== undefined; at = at.parentElement) {
    const { overflowY } = getComputedStyle(at)
    if (overflowY === 'auto' || overflowY === 'scroll') return at
  }
  return document.scrollingElement ?? document.documentElement
}

/** Takes what scrolls the conversation to its end, where the newest entry is and the box to write is. */
function toEnd(content: HTMLElement | null): void {
  const scroller = scrollerOf(content)
  scroller.scrollTop = scroller.scrollHeight
}

/**
 * Takes the conversation to its end each time `moment` changes (while `isReady`), and keeps it there for a short while as `content` grows, until the owner scrolls or
 * presses a key themselves: what is drawn late must not leave the newest entry below the fold.
 */
export function useScrollToEnd(moment: unknown, isReady: boolean, content: RefObject<HTMLElement | null>): void {
  useEffect(() => {
    if (!isReady) return
    toEnd(content.current)
    let isHeld = true
    const release = (): void => {
      isHeld = false
    }
    for (const kind of BY_HAND) window.addEventListener(kind, release, { passive: true, once: true })
    const observer = typeof ResizeObserver === 'undefined' ? undefined : new ResizeObserver(() => (isHeld ? toEnd(content.current) : undefined))
    if (content.current !== null) observer?.observe(content.current)
    const timer = setTimeout(release, HOLD_MS)
    return () => {
      clearTimeout(timer)
      observer?.disconnect()
      for (const kind of BY_HAND) window.removeEventListener(kind, release)
    }
  }, [moment, isReady, content])
}
