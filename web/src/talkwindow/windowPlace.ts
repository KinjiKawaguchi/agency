import type { Position } from './windowState'

/** The window's size on a screen wide enough to float it, and the room it keeps from the edges and from what is reserved at the bottom. */
export const WINDOW_WIDTH = 340
export const WINDOW_HEIGHT = 430
export const EDGE = 16
/** The room kept over a bar that sticks to the foot of the page. */
export const OVER_BAR = 12
/** The least height the window is drawn at, however little room there is. */
export const LEAST_HEIGHT = 220

export interface Viewport {
  width: number
  height: number
}

/** Where the window is drawn, and how big. */
export interface Placed extends Position {
  width: number
  height: number
}

const between = (value: number, least: number, most: number): number => Math.min(Math.max(value, least), Math.max(least, most))

/** The lowest the window's bottom edge goes: the edge's room, or the room over the bar that is reserved at the foot, whichever is higher. */
export const lowestBottom = (reserved: number): number => (reserved > 0 ? reserved + OVER_BAR : EDGE)

/**
 * Where a window with a kept position is drawn on a screen: it cannot leave the screen, cannot go below the bar that sticks to the foot of the page (a window that was moved onto the
 * bar is pushed up over it), and is no taller than the room above that bar. The kept position is not changed by this: the same position is drawn at the place it was moved to again where
 * there is no bar.
 */
export function placed(position: Position | null, viewport: Viewport, reserved: number): Placed {
  const wanted = position ?? { right: EDGE, bottom: EDGE }
  const lowest = lowestBottom(reserved)
  const width = Math.min(WINDOW_WIDTH, Math.max(0, viewport.width - 2 * EDGE))
  const height = Math.max(Math.min(LEAST_HEIGHT, viewport.height), Math.min(WINDOW_HEIGHT, viewport.height - lowest - EDGE))
  return {
    width,
    height,
    right: between(wanted.right, 0, viewport.width - width),
    bottom: between(wanted.bottom, lowest, viewport.height - height),
  }
}
