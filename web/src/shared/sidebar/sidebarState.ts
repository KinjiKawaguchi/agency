/** The sidebars of the app: each keeps its own state and width, under its own name. */
export type SidebarName = 'inbox' | 'units' | 'drawer' | 'talk'

/** Which edge of the window a sidebar stands against: the edge it is dragged from is the other one. */
export type SidebarSide = 'left' | 'right'

/** What a sidebar is: its name, its side, and the widths it may take, in CSS pixels. */
export interface SidebarSpec {
  name: SidebarName
  side: SidebarSide
  /** Its width for a browser that has kept none. */
  initial: number
  min: number
  max: number
  /** Whether it can be hidden and shown again. One that can starts hidden, in a browser that has kept nothing; one that cannot is shown, whatever a browser has kept. */
  canHide: boolean
}

/** How a sidebar was left: hidden or shown, and how wide it is when it is shown. */
export interface SidebarState {
  isHidden: boolean
  width: number
}

/** The share of the window's width a sidebar may take at most, so that what it stands beside keeps room. */
export const WINDOW_SHARE = 0.4

/** How far one press of an arrow key moves the edge. */
export const KEY_STEP = 16

export const firstState = (spec: SidebarSpec): SidebarState => ({ isHidden: spec.canHide, width: spec.initial })

/** The widest the sidebar may be in a window this wide: its own most, or the window's share, whichever is less, and never less than its least. */
export const widestIn = (spec: SidebarSpec, windowWidth: number): number => Math.max(spec.min, Math.min(spec.max, Math.floor(windowWidth * WINDOW_SHARE)))

/** A width brought into the sidebar's range in a window this wide; a width that is not a number is its initial one. */
export function widthWithin(spec: SidebarSpec, width: number, windowWidth: number): number {
  const asked = Number.isFinite(width) ? Math.round(width) : spec.initial
  return Math.min(widestIn(spec, windowWidth), Math.max(spec.min, asked))
}

/** What a kept value says; a value that cannot be read (another shape, text that does not parse, nothing kept) is the sidebar's first state. */
export function parseSidebar(spec: SidebarSpec, raw: string | null): SidebarState {
  if (raw === null) return firstState(spec)
  let value: unknown
  try {
    value = JSON.parse(raw)
  } catch {
    return firstState(spec)
  }
  if (typeof value !== 'object' || value === null) return firstState(spec)
  const given = value as Record<string, unknown>
  const isHidden = spec.canHide && given.hidden !== false
  const width = typeof given.width === 'number' && Number.isFinite(given.width) && given.width > 0 ? given.width : spec.initial
  return { isHidden, width }
}

export const serializeSidebar = (state: SidebarState): string => JSON.stringify({ hidden: state.isHidden, width: state.width })

/** The width an arrow, Home or End key gives, or none for any other key. An arrow toward the sidebar's own side makes it narrower. */
export function widthByKey(spec: SidebarSpec, width: number, key: string, windowWidth: number): number | undefined {
  const wider = spec.side === 'left' ? 'ArrowRight' : 'ArrowLeft'
  const narrower = spec.side === 'left' ? 'ArrowLeft' : 'ArrowRight'
  if (key === wider) return widthWithin(spec, width + KEY_STEP, windowWidth)
  if (key === narrower) return widthWithin(spec, width - KEY_STEP, windowWidth)
  if (key === 'Home') return spec.min
  if (key === 'End') return widestIn(spec, windowWidth)
  return undefined
}

/** The width the edge gives when it is dragged by `moved` pixels from where it was taken at `from` wide: rightward widens a left sidebar and narrows a right one. */
export const widthByDrag = (spec: SidebarSpec, from: number, moved: number, windowWidth: number): number => widthWithin(spec, spec.side === 'left' ? from + moved : from - moved, windowWidth)
