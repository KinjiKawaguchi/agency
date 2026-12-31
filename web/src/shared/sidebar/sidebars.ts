import type { SidebarName, SidebarSpec } from './sidebarState'

/**
 * Every sidebar of the app, with its side and its widths. The inbox's list starts wide enough for a title in one or two lines, the tree of units between the widths it had, the drawer of a request's
 * page and the docked talk window as wide as they were drawn; only the drawer can be hidden,
 * and it starts so, as a request's page opens on the page alone. The talk window is minimized instead, which is its own state.
 */
export const SIDEBARS: Readonly<Record<SidebarName, SidebarSpec>> = {
  inbox: { name: 'inbox', side: 'left', initial: 296, min: 180, max: 420, canHide: false },
  units: { name: 'units', side: 'left', initial: 320, min: 240, max: 560, canHide: false },
  drawer: { name: 'drawer', side: 'right', initial: 320, min: 280, max: 640, canHide: true },
  talk: { name: 'talk', side: 'right', initial: 360, min: 300, max: 640, canHide: false },
}
