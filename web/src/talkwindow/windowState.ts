/** The conversation a window shows: the one the node names by its team and its `talkWith`. */
export interface Place {
  org: string
  team: string
  talkWith: string
}

/** Where the window sits while it floats: how far its right and its bottom edges are from the right and the bottom edges of the screen. */
export interface Position {
  right: number
  bottom: number
}

/** How big the window was made while it floats, by dragging its edges or with the keys on them. */
export interface Size {
  width: number
  height: number
}

/**
 * What the window keeps from one page to the next and from one visit to the next, on this device only: the conversation, how it is shown (floating at a place, or docked
 * at the side), whether it is open, minimized to its head or closed, where it was moved to and how big it was made. What is typed in it is the conversation's draft, which is not here.
 */
export interface WindowState {
  layout: 'floating' | 'docked'
  presence: 'open' | 'minimized' | 'closed'
  place: Place | null
  position: Position | null
  size: Size | null
}

/** A device that has not used the window: it is closed, which leaves only the way to open it. */
export const FIRST: WindowState = { layout: 'floating', presence: 'closed', place: null, position: null, size: null }

export const isSamePlace = (one: Place | null, other: Place | null): boolean =>
  one === other || (one !== null && other !== null && one.org === other.org && one.team === other.team && one.talkWith === other.talkWith)

/** Opens the conversation of a place in the window, whatever the window was doing. */
export const opened = (state: WindowState, place: Place): WindowState => ({ ...state, presence: 'open', place })

/** Opens the window again as it was: from the pill, or from what is left after it was closed. */
export const reopened = (state: WindowState): WindowState => ({ ...state, presence: 'open' })

export const minimized = (state: WindowState): WindowState => ({ ...state, presence: 'minimized' })

export const closed = (state: WindowState): WindowState => ({ ...state, presence: 'closed' })

export const docked = (state: WindowState): WindowState => ({ ...state, layout: 'docked' })

export const floated = (state: WindowState): WindowState => ({ ...state, layout: 'floating' })

export const moved = (state: WindowState, position: Position): WindowState => ({ ...state, position })

/** Made bigger or smaller by one of its edges: the size, and where it is now (an edge that moved moves the window's place). */
export const resized = (state: WindowState, position: Position, size: Size): WindowState => ({ ...state, position, size })

const isLength = (value: unknown): value is number => typeof value === 'number' && Number.isFinite(value) && value >= 0

const isMeasure = (value: unknown): value is number => typeof value === 'number' && Number.isFinite(value) && value > 0

const isName = (value: unknown): value is string => typeof value === 'string' && value !== ''

/** What a stored value says; anything that is not a window's state (a value of another shape, one that does not parse) is a device that has not used the window. */
export function parseState(raw: string | null): WindowState {
  if (raw === null) return FIRST
  let value: unknown
  try {
    value = JSON.parse(raw)
  } catch {
    return FIRST
  }
  if (typeof value !== 'object' || value === null) return FIRST
  const given = value as Record<string, unknown>
  const place = given.place
  const position = given.position
  const size = given.size
  const hasPlace = typeof place === 'object' && place !== null && isName((place as Record<string, unknown>).org) && isName((place as Record<string, unknown>).team) && isName((place as Record<string, unknown>).talkWith)
  const hasPosition = typeof position === 'object' && position !== null && isLength((position as Record<string, unknown>).right) && isLength((position as Record<string, unknown>).bottom)
  const hasSize = typeof size === 'object' && size !== null && isMeasure((size as Record<string, unknown>).width) && isMeasure((size as Record<string, unknown>).height)
  return {
    layout: given.layout === 'docked' ? 'docked' : 'floating',
    presence: given.presence === 'open' || given.presence === 'minimized' ? given.presence : 'closed',
    place: hasPlace ? { org: (place as Place).org, team: (place as Place).team, talkWith: (place as Place).talkWith } : null,
    position: hasPosition ? { right: (position as Position).right, bottom: (position as Position).bottom } : null,
    size: hasSize ? { width: (size as Size).width, height: (size as Size).height } : null,
  }
}

export const serializeState = (state: WindowState): string => JSON.stringify(state)
