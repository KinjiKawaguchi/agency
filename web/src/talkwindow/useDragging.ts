import { useRef, useState, type MouseEvent, type PointerEvent } from 'react'
import { floatedFrom, isInDockZone, placed, type Placed, type Viewport } from './windowPlace'
import type { Position } from './windowState'

/** What the window is, once it is let go. */
export type Letting = { kind: 'moved'; position: Position } | { kind: 'docked' }

export interface Held {
  /** Where the window is while it is held. */
  now: Placed
  /** Where a floating window was when it was picked up (the dotted outline shows it); none for one taken from the side. */
  origin: Placed | null
  /** The pointer is at the right edge: let go there, the window docks (the place it would take is shown). */
  isOverDock: boolean
}

export interface Dragging {
  /** The window while it is held; none when it is not. */
  held: Held | null
  /** What the part that is taken hold of (the window's head) gets. */
  grip: {
    onPointerDown: (event: PointerEvent<HTMLElement>) => void
    onPointerMove: (event: PointerEvent<HTMLElement>) => void
    onPointerUp: (event: PointerEvent<HTMLElement>) => void
    onPointerCancel: (event: PointerEvent<HTMLElement>) => void
    onClickCapture: (event: MouseEvent<HTMLElement>) => void
  }
}

interface Start {
  x: number
  y: number
  /** Where the window starts to follow the pointer from; none until the pointer has gone far enough to be a hold and not a press. */
  origin: Placed | null
}

/** How far the pointer goes before a press on the head is a hold: a press that goes less is a press of what is under it (the other party's name). */
const HOLD_AFTER = 4

/** The buttons of the head are pressed, never held; the other party's name is pressed, or held to move the window. */
const isControl = (target: EventTarget): boolean => target instanceof Element && target.closest('button:not(.tw-who), a, input, textarea, select') !== null

interface Where {
  /** Where the window is drawn when it floats. */
  at: Placed
  viewport: Viewport
  reserved: number
  isDocked: boolean
}

/**
 * Moving the window by its head: it follows the pointer, cannot leave the screen or go below the reserved bottom (`placed`), and stays where it is let go. Let go with the pointer at the right
 * edge of the screen, it docks there; a docked window's head taken away from the side floats it, under the pointer. A press on a button of the head is the button's, not a hold, and a press
 * on the name that does not move is the name's.
 */
export function useDragging({ at, viewport, reserved, isDocked }: Where, onLet: (letting: Letting) => void): Dragging {
  const start = useRef<Start | null>(null)
  const hasHeld = useRef(false)
  const [held, setHeld] = useState<Held | null>(null)
  const originOf = (event: PointerEvent<HTMLElement>, begun: Start): Placed => {
    if (!isDocked) return at
    const head = event.currentTarget.getBoundingClientRect()
    return floatedFrom(at, begun.x, { left: head.left, top: head.top, width: head.width }, viewport, reserved)
  }
  const follow = (event: PointerEvent<HTMLElement>): Held | null => {
    const begun = start.current
    if (begun === null || begun.origin === null) return null
    const now = placed({ right: begun.origin.right - (event.clientX - begun.x), bottom: begun.origin.bottom - (event.clientY - begun.y) }, begun.origin, viewport, reserved)
    return { now, origin: isDocked ? null : begun.origin, isOverDock: isInDockZone(event.clientX, viewport) }
  }
  const end = (): void => {
    start.current = null
    setHeld(null)
  }
  return {
    held,
    grip: {
      onPointerDown: (event) => {
        if (event.button !== 0 || isControl(event.target)) return
        hasHeld.current = false
        // The pointer is taken by what it pressed, so that the head follows it off the head, and a press of the name that does not move stays the name's click.
        const pressed = event.target instanceof Element ? event.target : event.currentTarget
        pressed.setPointerCapture?.(event.pointerId)
        start.current = { x: event.clientX, y: event.clientY, origin: null }
      },
      onPointerMove: (event) => {
        const begun = start.current
        if (begun === null) return
        if (begun.origin === null) {
          if (Math.hypot(event.clientX - begun.x, event.clientY - begun.y) < HOLD_AFTER) return
          start.current = { ...begun, origin: originOf(event, begun) }
          hasHeld.current = true
        }
        setHeld(follow(event))
      },
      onPointerUp: (event) => {
        const next = follow(event)
        end()
        if (next === null) return
        onLet(next.isOverDock ? { kind: 'docked' } : { kind: 'moved', position: { right: next.now.right, bottom: next.now.bottom } })
      },
      onPointerCancel: end,
      onClickCapture: (event) => {
        // The click that ends a hold is not a press of the name it began on. A click of the keys (no pointer: `detail` 0) is always the name's, and a new press forgets the hold.
        if (!hasHeld.current || event.detail === 0) return
        hasHeld.current = false
        event.stopPropagation()
        event.preventDefault()
      },
    },
  }
}
