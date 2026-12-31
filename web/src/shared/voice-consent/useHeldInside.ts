import { useEffect, useRef, type SyntheticEvent } from 'react'

const stop = (event: SyntheticEvent): void => event.stopPropagation()

/**
 * Keeps what is pressed while the question stands from the page under it, which listens on the document: its keys send, pick and move, and a press outside its menu closes that menu, with the
 * microphone that asked. Escape leaves the question alone, wherever the focus is. Gives what goes on an element around the question: its events come there though it is drawn elsewhere.
 */
export function useHeldInside(isOpen: boolean, onClose: () => void) {
  const close = useRef(onClose)
  useEffect(() => {
    close.current = onClose
  })
  useEffect(() => {
    if (!isOpen) return undefined
    const onKey = (event: KeyboardEvent): void => {
      const isEscape = event.key === 'Escape' && !event.isComposing
      const isInside = event.target instanceof Element && event.target.closest('[role="alertdialog"]') !== null
      // Tab brings the focus back into the question, also from outside it.
      if (!isEscape && (isInside || event.key === 'Tab')) return
      event.preventDefault()
      event.stopPropagation()
      if (isEscape) close.current()
    }
    document.addEventListener('keydown', onKey, true)
    return () => document.removeEventListener('keydown', onKey, true)
  }, [isOpen])
  return { onKeyDown: stop, onPointerDown: stop }
}
