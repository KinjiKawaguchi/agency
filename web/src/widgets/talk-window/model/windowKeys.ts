import { useCallback, useEffect, useRef, type RefObject } from 'react'
import { closed, type WindowState } from './windowState'

/** Closes the window, and leaves the choice of a conversation (so that it opens on its conversation again). */
export function useShut(change: (how: (state: WindowState) => WindowState) => void, onChoosing: (isChoosing: boolean) => void): () => void {
  return useCallback(() => {
    change(closed)
    onChoosing(false)
  }, [change, onChoosing])
}

/**
 * Escape closes the open window, pressed in it or where nothing has the keyboard (the page is idle). Pressed in another part of the page, it is that part's: a field or a sheet that has the
 * keyboard takes it, and so does anything that already answered it (a key that is taken is not a close). While an explanation (an ⓘ) is open in the window the key closes that alone. A minimized window is left as it is.
 */
export function useCloseOnEscape(inside: RefObject<HTMLElement | null>, close: () => void, isOpen: boolean): void {
  useEffect(() => {
    if (!isOpen) return undefined
    const onKey = (event: globalThis.KeyboardEvent): void => {
      if (event.key !== 'Escape' || event.isComposing || event.defaultPrevented) return
      if (inside.current?.querySelector('[data-slot="info"][aria-expanded="true"]') != null) return
      const target = event.target
      const isIdle = target === document.body || target === document.documentElement
      if (isIdle || (target instanceof Node && inside.current?.contains(target) === true)) close()
    }
    document.addEventListener('keydown', onKey)
    return () => document.removeEventListener('keydown', onKey)
  }, [inside, close, isOpen])
}

/**
 * Where the keyboard goes as the window opens and minimizes. Opened from a tab or from a button of a page, what the keyboard was on is behind it, so it goes to the window; minimized with the
 * keyboard in it, the keyboard goes to the button that opens it again (the one that was pressed is gone), and opened again from the head it goes back into the window.
 */
export function useFocusOnPresence(inside: RefObject<HTMLElement | null>, presence: WindowState['presence'], takesFocus: boolean): void {
  const was = useRef<WindowState['presence'] | null>(null)
  const takesFocusFirst = useRef(takesFocus)
  useEffect(() => {
    const before = was.current
    was.current = presence
    const element = inside.current
    if (element === null || presence === 'closed') return
    if (before === null) {
      if (takesFocusFirst.current && presence === 'open') element.focus({ preventScroll: true })
      return
    }
    if (before === presence) return
    if (presence === 'open') {
      element.focus({ preventScroll: true })
      return
    }
    // The keyboard was in the window, or on what was taken away with it (the open sheet): it is not left on nothing.
    const active = document.activeElement
    if (active === null || active === document.body || element.contains(active)) element.querySelector<HTMLElement>('.tw-restore')?.focus()
  }, [inside, presence])
}
