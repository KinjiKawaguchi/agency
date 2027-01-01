import { useLayoutEffect, useRef, type RefObject } from 'react'

const OPEN_CARD = 'li:not([aria-hidden]) > * :not([hidden]) > .signers-card'

/** Scrolls the page by `distance`, and makes it long enough for that where it is too short. */
function scrollPage(distance: number): void {
  const page = document.documentElement
  const wanted = page.scrollTop + distance
  page.scrollTop = wanted
  if (wanted - page.scrollTop < 1) return
  document.body.style.minHeight = `${wanted + page.clientHeight}px`
  page.scrollTop = wanted
}

const letGo = (): void => {
  document.body.style.minHeight = ''
  document.body.style.overflowAnchor = ''
}

/**
 * Keeps the open card where it is on the screen while lines come in above it, so that its approval does not come under a finger that was about to press something else: the page scrolls
 * by as much as came in. The length that the page was given for it is let go with the card.
 */
export function useCardInPlace(opened: string | undefined, cards: RefObject<HTMLElement | null>): void {
  const last = useRef<{ opened: string; top: number }>(undefined)
  // After every draw: what came in above is known only from where the card stands.
  useLayoutEffect(() => {
    const card = cards.current?.querySelector(OPEN_CARD)
    const section = card?.closest('section')
    const before = last.current
    last.current = undefined
    if (opened === undefined || !card || !section) return letGo()
    const top = card.getBoundingClientRect().top - section.getBoundingClientRect().top
    last.current = { opened, top }
    // Chrome and Firefox keep what is in view in its place themselves, though not every time: together with this the page would scroll twice as far. The page takes it from `body`.
    document.body.style.overflowAnchor = 'none'
    if (before?.opened === opened && before.top !== top) scrollPage(top - before.top)
  })
  useLayoutEffect(() => letGo, [])
}
