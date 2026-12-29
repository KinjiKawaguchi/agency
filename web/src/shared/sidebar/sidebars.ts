import type { SidebarName, SidebarSpec } from './sidebarState'

/**
 * Every sidebar of the app, with its side and its widths. The inbox's list starts wide enough for a title in one or two lines, the tree of units between the widths it had, the drawer of a request's
 * page and the docked talk window as wide as they were drawn; the drawer starts hidden, as a request's page opens on the page alone.
 */
export const SIDEBARS: Readonly<Record<SidebarName, SidebarSpec>> = {
  inbox: { name: 'inbox', side: 'left', initial: 296, min: 180, max: 420, isInitiallyHidden: false },
  units: { name: 'units', side: 'left', initial: 320, min: 240, max: 560, isInitiallyHidden: false },
  drawer: { name: 'drawer', side: 'right', initial: 370, min: 280, max: 640, isInitiallyHidden: true },
  talk: { name: 'talk', side: 'right', initial: 330, min: 280, max: 640, isInitiallyHidden: false },
}
