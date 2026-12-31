import type { CSSProperties, ReactNode } from 'react'
import { useMediaQuery } from '../useMediaQuery'
import { SidebarEdge } from './SidebarEdge'
import type { SidebarControl } from './useSidebar'
import './sidebar.css'

/** The width below which the app is one screen at a time (shell.css): a sidebar there is a screen of its own or a cover, with no edge to drag. */
const PHONE = '(max-width: 719px)'

interface SidebarProps {
  sidebar: SidebarControl
  /** The id of the sidebar, which its edge names as what it controls. */
  id: string
  className?: string
  /** Nothing stands beside it, so it has the whole page: no edge to drag, and what it holds stays where it is for when something does. */
  isAlone?: boolean
  children: ReactNode
}

/**
 * A sidebar of the app: as wide as it was left, with an edge that is dragged or moved with the keys to make it wider or narrower. One that can be hidden (`canHide`) is hidden with Enter on its
 * edge or by the button of its own head, and shown again by another control of the screen: nothing stands in its place meanwhile. Its state and width are kept in this browser, each sidebar
 * under its own name (`useSidebar`). On a phone it is only what it holds.
 */
export function Sidebar({ sidebar, id, className, isAlone = false, children }: SidebarProps) {
  const isPhone = useMediaQuery(PHONE)
  if (isPhone) return <>{children}</>
  if (sidebar.isHidden) return null
  const classes = `sidebar${className === undefined ? '' : ` ${className}`}`
  const style = { '--sidebar-w': `${sidebar.width}px` } as CSSProperties
  return (
    <div id={id} className={isAlone ? `${classes} is-alone` : classes} data-side={sidebar.spec.side} style={style}>
      <div className="sidebar-body">{children}</div>
      {isAlone ? null : <SidebarEdge sidebar={sidebar} controls={id} onHide={sidebar.spec.canHide ? () => sidebar.setHidden(true) : undefined} />}
    </div>
  )
}
