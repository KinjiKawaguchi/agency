import { useRef, type KeyboardEvent, type PointerEvent } from 'react'
import { useI18n } from '../../i18n'
import { widestIn, widthByDrag, widthByKey } from './sidebarState'
import type { SidebarControl } from './useSidebar'
import '../../i18n/areas/sidebars'

interface SidebarEdgeProps {
  sidebar: SidebarControl
  /** The id of what the edge sizes. */
  controls: string
  /** Hides the sidebar, at Enter on the edge. Left out, the sidebar cannot be hidden and Enter does nothing. */
  onHide?: () => void
}

/**
 * The edge of a sidebar that makes it wider or narrower: dragged, or focused and moved with the arrow keys (Home and End for its least and its most); Enter hides a
 * sidebar that can be hidden. A window splitter as WAI-ARIA has it: a separator whose value is the sidebar's width.
 */
export function SidebarEdge({ sidebar, controls, onHide }: SidebarEdgeProps) {
  const { t } = useI18n()
  const words = t.sidebars
  const name = words.names[sidebar.spec.name]
  const taken = useRef<{ x: number; width: number } | null>(null)
  const onKeyDown = (event: KeyboardEvent<HTMLDivElement>): void => {
    if (event.key === 'Enter' && onHide !== undefined) {
      event.preventDefault()
      onHide()
      return
    }
    const next = widthByKey(sidebar.spec, sidebar.width, event.key, sidebar.windowWidth)
    if (next === undefined) return
    event.preventDefault()
    sidebar.setWidth(next)
  }
  const onPointerDown = (event: PointerEvent<HTMLDivElement>): void => {
    if (event.button !== 0) return
    event.preventDefault()
    event.currentTarget.setPointerCapture?.(event.pointerId)
    taken.current = { x: event.clientX, width: sidebar.width }
  }
  const onPointerMove = (event: PointerEvent<HTMLDivElement>): void => {
    const from = taken.current
    if (from === null) return
    sidebar.setWidth(widthByDrag(sidebar.spec, from.width, event.clientX - from.x, window.innerWidth))
  }
  const letGo = (): void => {
    taken.current = null
  }
  return (
    <div
      role="separator"
      aria-orientation="vertical"
      aria-label={words.width(name)}
      aria-controls={controls}
      aria-valuenow={sidebar.width}
      aria-valuemin={sidebar.spec.min}
      aria-valuemax={widestIn(sidebar.spec, sidebar.windowWidth)}
      title={onHide === undefined ? words.keys : words.keysAndHide}
      tabIndex={0}
      className="sidebar-edge"
      data-side={sidebar.spec.side}
      onKeyDown={onKeyDown}
      onPointerDown={onPointerDown}
      onPointerMove={onPointerMove}
      onPointerUp={letGo}
      onPointerCancel={letGo}
    />
  )
}
