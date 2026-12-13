import type { Position, Size } from './windowState'

/** The window's size on a screen wide enough to float it, before it is made bigger or smaller, and the room it keeps from the edges and from what is reserved at the bottom. */
export const WINDOW_WIDTH = 340
export const WINDOW_HEIGHT = 430
export const EDGE = 16
/** The room kept over a bar that sticks to the foot of the page. */
export const OVER_BAR = 12
/** The least height the window is drawn at, however little room there is; also the least it can be made by its edges. */
export const LEAST_HEIGHT = 220
/** The narrowest and the widest the window can be made by its edges (the screen may draw it narrower still). */
export const LEAST_WIDTH = 280
export const MOST_WIDTH = 720
/** How far one press of an arrow key on an edge moves it. */
export const KEY_STEP = 16
/** How near the right edge of the screen the pointer that holds the window has to be to dock it there when it is let go. */
export const DOCK_ZONE = 32

export interface Viewport {
  width: number
  height: number
}

/** Where the window is drawn, and how big. */
export interface Placed extends Position {
  width: number
  height: number
}

/** The edges that one handle moves: a side moves one, a corner two. */
export interface Edges {
  left: boolean
  right: boolean
  top: boolean
  bottom: boolean
}

const between = (value: number, least: number, most: number): number => Math.min(Math.max(value, least), Math.max(least, most))

/** The lowest the window's bottom edge goes: the edge's room, or the room over the bar that is reserved at the foot, whichever is higher. */
export const lowestBottom = (reserved: number): number => (reserved > 0 ? reserved + OVER_BAR : EDGE)

/** The tallest the window can be: the room above what is reserved at the foot. */
export const mostHeight = (viewport: Viewport, reserved: number): number => viewport.height - lowestBottom(reserved) - EDGE

/**
 * Where a window with a kept position and size is drawn on a screen: it cannot leave the screen, cannot go below the bar that sticks to the foot of the page (a window that was moved onto
 * the bar is pushed up over it), is no taller than the room above that bar, and is between the least and the most it can be made. What is kept is not changed by this: the same position
 * and size are drawn as they were made again where there is room.
 */
export function placed(position: Position | null, size: Size | null, viewport: Viewport, reserved: number): Placed {
  const wanted = position ?? { right: EDGE, bottom: EDGE }
  const made = size ?? { width: WINDOW_WIDTH, height: WINDOW_HEIGHT }
  const width = Math.min(between(made.width, LEAST_WIDTH, MOST_WIDTH), Math.max(0, viewport.width - 2 * EDGE))
  const height = Math.max(Math.min(LEAST_HEIGHT, viewport.height), Math.min(Math.max(made.height, LEAST_HEIGHT), mostHeight(viewport, reserved)))
  return {
    width,
    height,
    right: between(wanted.right, 0, viewport.width - width),
    bottom: between(wanted.bottom, lowestBottom(reserved), viewport.height - height),
  }
}

/**
 * The window made bigger or smaller by the edges of a handle, moved by `dx` and `dy` from where it was held: an edge follows the pointer and the edge across from it stays, until the window
 * is as small or as big as it can be made or reaches the side of the screen (or the bar at the foot), where the edge stops.
 */
export function resizedFrom(start: Placed, edges: Edges, dx: number, dy: number, viewport: Viewport, reserved: number): Placed {
  const left = viewport.width - start.right - start.width
  const top = viewport.height - start.bottom - start.height
  const widthRoom = edges.left ? viewport.width - start.right : edges.right ? viewport.width - left : start.width
  const heightRoom = edges.top ? viewport.height - start.bottom : edges.bottom ? viewport.height - top - lowestBottom(reserved) : start.height
  const wantedWidth = edges.left ? start.width - dx : edges.right ? start.width + dx : start.width
  const wantedHeight = edges.top ? start.height - dy : edges.bottom ? start.height + dy : start.height
  const width = between(wantedWidth, LEAST_WIDTH, Math.min(MOST_WIDTH, widthRoom))
  const height = between(wantedHeight, LEAST_HEIGHT, Math.min(mostHeight(viewport, reserved), heightRoom))
  const right = edges.right ? viewport.width - left - width : start.right
  const bottom = edges.bottom ? viewport.height - top - height : start.bottom
  return placed({ right, bottom }, { width, height }, viewport, reserved)
}

/** A pointer this near the right edge of the screen docks the window it holds there. */
export const isInDockZone = (x: number, viewport: Viewport): boolean => x >= viewport.width - DOCK_ZONE

/**
 * The floating window that a docked one becomes when its head is taken away from the side: at its floating size, with its top where the docked head's top is and the pointer as far along
 * its head as it was along the docked head. It then follows the pointer from there.
 */
export function floatedFrom(floating: Placed, pointerX: number, docked: { left: number; top: number; width: number }, viewport: Viewport, reserved: number): Placed {
  const along = docked.width > 0 ? (pointerX - docked.left) / docked.width : 0
  const left = pointerX - along * floating.width
  return placed({ right: viewport.width - left - floating.width, bottom: viewport.height - docked.top - floating.height }, floating, viewport, reserved)
}

/** About how high the window's head is: a minimized window, which is its head alone, keeps this much room above the bar at the foot of the page. */
export const HEAD_HEIGHT = 56
