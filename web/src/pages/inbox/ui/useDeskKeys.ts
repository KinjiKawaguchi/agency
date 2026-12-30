import { useEffect, useRef } from 'react'
import { isSendKey } from '@/shared/sendKey'

export interface DeskKeyActions {
  /** Moves the open document by one place. */
  onMove: (step: 1 | -1) => void
  /** Picks the nth option (1-based) of the open document. */
  onPick: (position: number) => void
  onSend: () => void
}

/**
 * True while focus is in a control that has the keys for itself: one that takes typed text, or one of the orders of the list (the common part's radio, which is no input).
 * A focused checkbox (an option of the box to decide) does not count.
 */
function hasKeysForItself(target: EventTarget | null): boolean {
  if (target instanceof HTMLElement && target.getAttribute('role') === 'radio') return true
  if (target instanceof HTMLTextAreaElement || target instanceof HTMLSelectElement) return true
  return target instanceof HTMLInputElement && target.type !== 'checkbox'
}

/**
 * j and k move through the pile, 1-9 pick an option (or take the choice back, when it is the chosen one), Cmd/Ctrl+Enter sends. A key a box took for itself (the box
 * to comment sends its comment, and prevents the default) is not read again here, and a key pressed inside an IME composition never sends. None is read while `isOff`: a screen over the
 * whole window has the keys, and nobody sees what they would do here.
 */
export function useDeskKeys(actions: DeskKeyActions, isOff = false): void {
  const latest = useRef({ ...actions, isOff })
  useEffect(() => {
    latest.current = { ...actions, isOff }
  })

  // Stryker disable ArrayDeclaration: the listener reads what it calls from a ref, so it is added once either way
  useEffect(() => {
    const onKeyDown = (event: KeyboardEvent) => {
      if (event.defaultPrevented || latest.current.isOff) return
      if (isSendKey(event)) {
        event.preventDefault()
        // A key held down repeats itself: that is no second press.
        if (!event.repeat) latest.current.onSend()
        return
      }
      if (event.metaKey || event.ctrlKey || event.altKey) return
      if (hasKeysForItself(event.target)) return
      if (event.key === 'j' || event.key === 'k') {
        // A sheet over the page (the box to decide, the confirmation) holds the keys: the list behind it does not move.
        if (document.querySelector('[role="dialog"][aria-modal="true"]') !== null) return
        event.preventDefault()
        latest.current.onMove(event.key === 'j' ? 1 : -1)
      } else if (/^[1-9]$/.test(event.key)) {
        latest.current.onPick(Number(event.key))
      }
    }
    document.addEventListener('keydown', onKeyDown)
    return () => document.removeEventListener('keydown', onKeyDown)
  }, [])
  // Stryker restore ArrayDeclaration
}
