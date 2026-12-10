import { useRef, useState, type PointerEvent } from 'react'
import { placed, type Placed, type Viewport } from './windowPlace'
import type { Position } from './windowState'

export interface Dragging {
  /** Where the window is while it is held, and where it was when it was picked up (the dotted outline shows it); none when it is not held. */
  held: { now: Placed; origin: Placed } | null
  /** What the part that is taken hold of (the window's head) gets. */
  grip: {
    onPointerDown: (event: PointerEvent<HTMLElement>) => void
    onPointerMove: (event: PointerEvent<HTMLElement>) => void
    onPointerUp: (event: PointerEvent<HTMLElement>) => void
    onPointerCancel: (event: PointerEvent<HTMLElement>) => void
  }
}

interface Start {
  x: number
  y: number
  origin: Placed
}

const isControl = (target: EventTarget): boolean => target instanceof Element && target.closest('button, a, input, textarea, select') !== null

/**
 * Moving the window by its head: it follows the pointer, cannot leave the screen or go below the reserved bottom (`placed`), and stays where it is let go (`onMoved` gets that place). A press
 * on a button of the head is the button's, not a hold.
 */
export function useDragging(at: Placed, viewport: Viewport, reserved: number, onMoved: (position: Position) => void): Dragging {
  const start = useRef<Start | null>(null)
  const [held, setHeld] = useState<{ now: Placed; origin: Placed } | null>(null)
  const follow = (event: PointerEvent<HTMLElement>): Placed | null => {
    const held = start.current
    if (held === null) return null
    return placed({ right: held.origin.right - (event.clientX - held.x), bottom: held.origin.bottom - (event.clientY - held.y) }, viewport, reserved)
  }
  return {
    held,
    grip: {
      onPointerDown: (event) => {
        if (event.button !== 0 || isControl(event.target)) return
        event.currentTarget.setPointerCapture?.(event.pointerId)
        start.current = { x: event.clientX, y: event.clientY, origin: at }
        setHeld({ now: at, origin: at })
      },
      onPointerMove: (event) => {
        const next = follow(event)
        if (next !== null && start.current !== null) setHeld({ now: next, origin: start.current.origin })
      },
      onPointerUp: (event) => {
        const next = follow(event)
        start.current = null
        setHeld(null)
        if (next !== null) onMoved({ right: next.right, bottom: next.bottom })
      },
      onPointerCancel: () => {
        start.current = null
        setHeld(null)
      },
    },
  }
}
