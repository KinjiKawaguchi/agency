import { useLayoutEffect, useRef, type RefObject } from 'react'

const OPEN_CARD = 'li:not([aria-hidden]) > * :not([hidden]) > .signers-card'

/** Scrolls the page by `distance`. Where it is too short for that, `end` grows: first to the lower edge of the window, from where on the page scrolls at all, then by what is missing. */
function scrollTo(page: Element, distance: number, end: HTMLElement): void {
  const wanted = page.scrollTop + distance
  const grow = (by: number): void => {
    if (by > 0) end.style.height = `${end.offsetHeight + Math.ceil(by)}px`
    page.scrollTop = wanted
  }
  grow(0)
  if (wanted - page.scrollTop < 1) return
  grow(page.clientHeight - end.getBoundingClientRect().bottom)
  grow(wanted - page.scrollTop)
}

/**
 * Keeps the open card where it is on the screen while lines come in above it, so that its approval does not come under a finger that was about to press something else: the page scrolls
 * by as much as came in. `spare` is the end of the page, which grows where the page has too little under the card to scroll that far; it is let go with the card.
 */
export function useCardInPlace(opened: string | undefined, cards: RefObject<HTMLElement | null>, spare: RefObject<HTMLElement | null>): void {
  const last = useRef<{ opened: string; top: number }>(undefined)
  // After every draw: what came in above is known only from where the card stands.
  useLayoutEffect(() => {
    const card = cards.current?.querySelector(OPEN_CARD)
    const section = card?.closest('section')
    const end = spare.current
    if (opened === undefined || !card || !section || end === null) {
      last.current = undefined
      end?.style.removeProperty('height')
      return
    }
    const top = card.getBoundingClientRect().top - section.getBoundingClientRect().top
    const before = last.current
    last.current = { opened, top }
    if (before === undefined || before.opened !== opened || before.top === top) return
    scrollTo(document.scrollingElement ?? document.documentElement, top - before.top, end)
  })
}
