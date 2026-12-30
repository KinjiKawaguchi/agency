import { useEffect, useRef, type RefObject } from 'react'

/** How long after it was taken to the end the page keeps itself there while its content grows (a reply drawn by the Markdown renderer, once its code has come). */
const HOLD_MS = 2000

/** What the owner does with their own hands: from the first of them on, the page is theirs, and is no longer held at the end. */
const BY_HAND = ['wheel', 'touchstart', 'keydown', 'pointerdown'] as const

/**
 * What scrolls the conversation: the nearest box around it that scrolls by itself (the conversation's own pane, on a wide screen), else the page. It is asked each time,
 * since the window can change between wide and narrow while the conversation is open.
 */
export function scrollerOf(content: HTMLElement | null): Element {
  for (let at = content?.parentElement; at !== null && at !== undefined; at = at.parentElement) {
    const { overflowY } = getComputedStyle(at)
    if (overflowY === 'auto' || overflowY === 'scroll') return at
  }
  return document.scrollingElement ?? document.documentElement
}

/** Takes what scrolls the conversation to its end, where the newest entry is and the box to write is: in one step, or gliding, so that what was there is seen to move up. */
export function toEnd(content: HTMLElement | null, isGliding = false): void {
  const scroller = scrollerOf(content)
  if (isGliding && typeof scroller.scrollTo === 'function' && window.matchMedia?.('(prefers-reduced-motion: reduce)').matches !== true) {
    scroller.scrollTo({ top: scroller.scrollHeight, behavior: 'smooth' })
  } else scroller.scrollTop = scroller.scrollHeight
}

/**
 * Takes the conversation to its end each time `moment` changes (while `isReady`), and keeps it there for a short while as `content` grows, until the owner scrolls or
 * presses a key themselves: what is drawn late must not leave the newest entry below the fold. The first time it is there at once, and after that it glides. `shouldFollow`
 * is asked at each moment, and where it says no the conversation stays where the owner reads it. `of` names whose content it is: another one is first shown at once.
 */
export function useScrollToEnd(moment: unknown, isReady: boolean, content: RefObject<HTMLElement | null>, shouldFollow: () => boolean, of: string, judge?: () => void): void {
  const stoodFor = useRef<string | undefined>(undefined)
  useEffect(() => {
    if (!isReady || !shouldFollow()) return
    const isGliding = stoodFor.current === of
    stoodFor.current = of
    // A direct link to an unsent message takes precedence over the opening separator.
    const start = isGliding ? null : content.current?.querySelector('.is-kept:target') ?? content.current?.querySelector('.talk-new-mark')
    const position = (): void => {
      if (!start) return toEnd(content.current, isGliding)
      start.scrollIntoView?.({ block: 'start' })
      judge?.()
    }
    position()
    let isHeld = true
    const release = (): void => {
      isHeld = false
    }
    for (const kind of BY_HAND) window.addEventListener(kind, release, { passive: true, once: true })
    const observer = typeof ResizeObserver === 'undefined' ? undefined : new ResizeObserver(() => (isHeld ? position() : undefined))
    if (content.current !== null) observer?.observe(content.current)
    const timer = setTimeout(release, HOLD_MS)
    return () => {
      clearTimeout(timer)
      observer?.disconnect()
      for (const kind of BY_HAND) window.removeEventListener(kind, release)
    }
  }, [moment, isReady, content, of, judge])
}
