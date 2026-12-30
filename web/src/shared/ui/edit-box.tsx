import { useEffect, useLayoutEffect, useRef, type ReactNode, type RefObject } from 'react'
import { Popover } from './popover'

/** How far the box stands from its button, and from the edges of the window, in px. */
const GAP = 6
const EDGE = 8

/**
 * Where the box stands in the window: its right edge under the button's, over the button where there is no room below, and never past an edge, also when the button itself was scrolled out
 * of the window. One that is higher than the window begins at its top.
 */
export function placeOfBox(button: Pick<DOMRect, 'right' | 'top' | 'bottom'>, box: { width: number; height: number }, page: { width: number; height: number }): { left: number; top: number } {
  const left = Math.max(EDGE, Math.min(button.right, page.width - EDGE) - box.width)
  const below = button.bottom + GAP
  const above = button.top - GAP - box.height
  const lowest = page.height - EDGE - box.height
  const wanted = below <= lowest ? below : above >= EDGE ? above : lowest
  return { left, top: Math.max(EDGE, Math.min(wanted, lowest)) }
}

interface EditBoxProps {
  /** The button that opened it: the box stands beside it, and gives the focus back to it. */
  button: RefObject<HTMLElement | null>
  /** What the box is called. */
  label: string
  /** While what was filled in is sent, the box stays: its answer has to be seen. */
  isBusy: boolean
  /** Escape, or a press outside. */
  onClose: () => void
  children: ReactNode
}

function usePositionedBox(button: EditBoxProps['button']) {
  const box = useRef<HTMLDivElement>(null)
  const place = useRef(() => {
    if (box.current === null || button.current === null) return
    const page = { width: document.documentElement.clientWidth, height: window.innerHeight }
    const { left, top } = placeOfBox(button.current.getBoundingClientRect(), { width: box.current.offsetWidth, height: box.current.offsetHeight }, page)
    box.current.style.left = `${left}px`
    box.current.style.top = `${top}px`
  })
  useLayoutEffect(() => {
    const opened = box.current
    const opener = button.current
    opened?.showPopover()
    opened?.focus()
    return () => {
      if (opened?.contains(document.activeElement)) opener?.focus()
    }
  }, [button])
  // A line that comes into the form makes it higher, so it is placed again whenever it is drawn.
  useLayoutEffect(() => place.current())
  useEffect(() => {
    const again = place.current
    window.addEventListener('resize', again)
    // What scrolls is a pane of the page, not the window, and a scroll does not bubble.
    document.addEventListener('scroll', again, true)
    return () => {
      window.removeEventListener('resize', again)
      document.removeEventListener('scroll', again, true)
    }
  }, [])
  return box
}

/**
 * A small form beside the button that opens it, for what is changed where it stands. It is drawn while it is open: the caller draws it at a press on the button, and takes it away at
 * `onClose`. The page behind it stays in use, and a press on it closes the box with what was typed.
 */
export function EditBox({ button, label, isBusy, onClose, children }: EditBoxProps) {
  const box = usePositionedBox(button)
  useEffect(() => {
    // The button's own press is its own to answer.
    const isOutside = ({ target }: Event): boolean => target instanceof Node && !box.current?.contains(target) && !button.current?.contains(target)
    // A press closes when it ends, and only one that began outside too. A finger that scrolls the page does not end as a press, so what was typed is not lost by it.
    let hasBegun = false
    const begin = (event: PointerEvent): void => {
      hasBegun = isOutside(event)
    }
    const cancel = (): void => {
      hasBegun = false
    }
    const end = (event: PointerEvent): void => {
      const isPress = hasBegun && isOutside(event)
      hasBegun = false
      if (isPress && !isBusy) onClose()
    }
    const key = (event: KeyboardEvent): void => {
      if (event.key !== 'Escape' || event.isComposing) return
      // One press closes one thing: what lies under the box does not hear it, also while the box itself has to stay.
      event.stopPropagation()
      if (!isBusy) onClose()
    }
    document.addEventListener('pointerdown', begin)
    document.addEventListener('pointercancel', cancel)
    document.addEventListener('pointerup', end)
    document.addEventListener('keydown', key, true)
    return () => {
      document.removeEventListener('pointerdown', begin)
      document.removeEventListener('pointercancel', cancel)
      document.removeEventListener('pointerup', end)
      document.removeEventListener('keydown', key, true)
    }
  }, [button, isBusy, onClose])
  return (
    <Popover ref={box} popover="manual" tabIndex={-1} aria-label={label} className="fixed inset-auto box-border max-h-[calc(100dvh-16px)] w-81 overflow-y-auto p-4 outline-none">
      {children}
    </Popover>
  )
}
