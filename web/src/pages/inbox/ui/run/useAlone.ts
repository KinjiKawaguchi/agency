import { useLayoutEffect, type RefObject } from 'react'

/** What is said over the page stays in reach while a screen has the window for itself. */
const STAYS = '.toasts'

/** Takes everything beside the screen out of reach for as long as it stands, and gives the focus back to what had it. */
export function useAlone(screen: RefObject<HTMLElement | null>): void {
  useLayoutEffect(() => {
    const box = screen.current
    if (box === null) return undefined
    const opener = document.activeElement
    const beside: Element[] = []
    for (let one: Element | null = box; one !== null && one !== document.body; one = one.parentElement) {
      for (const other of one.parentElement?.children ?? [] /* stand-in-ok(routing): what stands beside it in the page; nothing for a part that is not in one */) {
        if (other !== one && !other.matches(STAYS) && !other.hasAttribute('inert')) beside.push(other)
      }
    }
    for (const other of beside) other.setAttribute('inert', '')
    return () => {
      for (const other of beside) other.removeAttribute('inert')
      if (opener instanceof HTMLElement) opener.focus()
    }
  }, [screen])
}
