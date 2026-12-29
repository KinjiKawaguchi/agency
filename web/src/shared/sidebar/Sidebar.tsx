import type { CSSProperties, ReactNode } from 'react'
import { useI18n } from '../../i18n'
import { IconButton } from '../../icons/IconButton'
import { useMediaQuery } from '../useMediaQuery'
import { SidebarEdge } from './SidebarEdge'
import type { SidebarControl } from './useSidebar'
import '../../i18n/areas/sidebars'
import './sidebar.css'

/** The width below which the app is one screen at a time (shell.css): a sidebar there is a screen of its own or a cover, with no edge to drag and nothing to hide. */
const PHONE = '(max-width: 719px)'

interface SidebarProps {
  sidebar: SidebarControl
  /** The id of the sidebar, which its edge and its buttons name as what they control. */
  id: string
  className?: string
  /**
   * What stands in its place while it is hidden. Left out, a strip at its edge with the button that shows it again; null, nothing (another control of the screen shows it); or the
   * sidebar's own folded form, which holds its own way to show it again.
   */
  folded?: ReactNode
  /** Whether the sidebar's head has its own button that hides it; otherwise one sits on its edge. */
  hasOwnHide?: boolean
  /** What hides the sidebar, when that is not its kept state (the talk window, which is minimized). */
  onHide?: () => void
  /** Nothing stands beside it, so it has the whole page: no edge to drag and nothing to hide, and what it holds stays where it is for when something does. */
  isAlone?: boolean
  children: ReactNode
}

/**
 * A sidebar of the app: as wide as it was left, with an edge that is dragged or moved with the keys to make it wider or narrower, and a way to hide it to its edge and show it again. Its
 * state and width are kept in this browser, each sidebar under its own name (`useSidebar`). On a phone it is only what it holds.
 */
export function Sidebar({ sidebar, id, className, folded, hasOwnHide = false, onHide, isAlone = false, children }: SidebarProps) {
  const { t } = useI18n()
  const isPhone = useMediaQuery(PHONE)
  if (isPhone) return <>{children}</>
  const words = t.sidebars
  const name = words.names[sidebar.spec.name]
  const classes = `sidebar${className === undefined ? '' : ` ${className}`}`
  if (sidebar.isHidden && !isAlone) {
    if (folded !== undefined) return <>{folded}</>
    return (
      <div id={id} className={`${classes} is-hidden`} data-side={sidebar.spec.side}>
        <IconButton icon="open" className="sidebar-show" label={words.show(name)} aria-expanded={false} aria-controls={id} onClick={() => sidebar.setHidden(false)} />
      </div>
    )
  }
  const hide = onHide ?? (() => sidebar.setHidden(true))
  const style = { '--sidebar-w': `${sidebar.width}px` } as CSSProperties
  return (
    <div id={id} className={isAlone ? `${classes} is-alone` : classes} data-side={sidebar.spec.side} style={style}>
      <div className="sidebar-body">{children}</div>
      {isAlone ? null : <SidebarEdge sidebar={sidebar} controls={id} onToggle={hide} />}
      {isAlone || hasOwnHide ? null : <IconButton icon="dock" className="sidebar-hide" label={words.hide(name)} aria-expanded aria-controls={id} onClick={hide} />}
    </div>
  )
}
