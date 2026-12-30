import { useEffect, useRef, type RefObject } from 'react'

interface RunKeys {
  onLeave: () => void
  onUndo: () => void
  onSkip: (() => void) | undefined
}

/** What lies over the screen and has the keys for itself: a dialog, a menu or a word that is open. What stands behind the screen, as the chat's window does, is out of reach and has none. */
export function isSomethingOver(screen: HTMLElement | null): boolean {
  const dialogs = [...document.querySelectorAll('dialog[open], [role="dialog"]:not([popover]), [role="alertdialog"]:not([popover])')]
  return [...dialogs.filter((one) => one !== screen), ...[...document.querySelectorAll('[popover]')].filter(isShown)].some((one) => one.closest('[inert]') === null)
}

/** The tests' page does not know the selector, and throws at it. */
function isShown(popover: Element): boolean {
  try {
    return popover.matches(':popover-open')
  } catch {
    return false
  }
}

/** Whether what has the focus takes the keys as text. */
export const isTyping = (target: EventTarget | null): boolean => target instanceof HTMLTextAreaElement || target instanceof HTMLSelectElement || (target instanceof HTMLInputElement && target.type !== 'checkbox')

/** The keys of the screen: Escape closes the comments, then the screen; z takes the last answer back; the right arrow or j leaves the request for last; l puts it off; c opens the comments. */
export function useRunKeys(screen: RefObject<HTMLElement | null>, keys: RunKeys): void {
  const latest = useRef(keys)
  useEffect(() => {
    latest.current = keys
  })
  useEffect(() => {
    const press = (selector: string): void => screen.current?.querySelector<HTMLElement>(selector)?.click()
    const onKeyDown = (event: KeyboardEvent): void => {
      if (event.defaultPrevented || event.isComposing || event.metaKey || event.ctrlKey || event.altKey || isSomethingOver(screen.current)) return
      if (event.key === 'Escape') {
        event.preventDefault()
        if (screen.current?.querySelector(COMMENTS_OPEN) == null) latest.current.onLeave()
        else press(COMMENTS_OPEN)
        return
      }
      const acts: Readonly<Record<string, (() => void) | undefined>> = {
        z: latest.current.onUndo,
        ArrowRight: latest.current.onSkip,
        j: latest.current.onSkip,
        l: () => press('.dock-later'),
        c: () => press(COMMENTS_SHUT),
      }
      const act = acts[event.key]
      if (act === undefined || event.repeat || isTyping(event.target)) return
      event.preventDefault()
      act()
    }
    window.addEventListener('keydown', onKeyDown)
    return () => window.removeEventListener('keydown', onKeyDown)
  }, [screen])
}

const COMMENTS_OPEN = '.request-comments [aria-pressed="true"]'
const COMMENTS_SHUT = '.request-comments [aria-pressed="false"]'
