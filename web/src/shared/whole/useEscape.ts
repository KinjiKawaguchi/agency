import { useEffect } from 'react'

/** What is open over the page and takes Escape for itself, wherever it is pressed: a dialog, and a popover (`isShown`). */
const OVER = 'dialog[open], [role="dialog"]:not([popover]), [role="alertdialog"]:not([popover])'

const isOver = (): boolean => document.querySelector(OVER) !== null || [...document.querySelectorAll('[popover]')].some((one) => isShown(one))
/** The talk window is beside the page and not over it: it takes Escape where it is pressed in it, or where nothing has the keyboard (its `useCloseOnEscape`). */
function isTalkWindows(target: EventTarget | null): boolean {
  const talk = document.querySelector('.tw-window:not(.is-minimized)')
  return talk !== null && (target === document.body || target === document.documentElement || (target instanceof Node && talk.contains(target)))
}
/** The tests' page does not know the selector, and throws at it. */
function isShown(popover: Element): boolean {
  try {
    return popover.matches(':popover-open')
  } catch {
    return false
  }
}

/** What a press sets and no one types in: its value stands in it from the start. */
const PRESSED: ReadonlySet<string> = new Set(['checkbox', 'radio'])
/** A field with something typed in it: Escape there is the field's (a search is emptied). */
const isInFilledField = (target: EventTarget | null): boolean =>
  (target instanceof HTMLTextAreaElement || (target instanceof HTMLInputElement && !PRESSED.has(target.type))) && target.value !== ''

/**
 * Leaves at Escape, unless something open over the page, or the field that is typed in, takes the key. What lies inside another that leaves at Escape too listens at the `document`,
 * which the key passes before the window: it takes the key, and the other stays.
 */
export function useEscape(isOn: boolean, leave: () => void, isInner = false): void {
  useEffect(() => {
    if (!isOn) return undefined
    const place: EventTarget = isInner ? document : window
    let isTaken = false
    // Looked at before anyone answers the key: what closes at it is gone by the time it comes back up.
    const before = (event: KeyboardEvent): void => {
      isTaken = event.key === 'Escape' && (isOver() || isTalkWindows(event.target) || isInFilledField(event.target))
    }
    const after = (event: KeyboardEvent): void => {
      if (event.key !== 'Escape' || isTaken || event.defaultPrevented || event.isComposing) return
      event.preventDefault()
      leave()
    }
    window.addEventListener('keydown', before, true)
    place.addEventListener('keydown', after as EventListener)
    return () => {
      window.removeEventListener('keydown', before, true)
      place.removeEventListener('keydown', after as EventListener)
    }
  }, [isOn, leave, isInner])
}
