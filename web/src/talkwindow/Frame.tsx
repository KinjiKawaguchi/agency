import { useRef, useState, type CSSProperties } from 'react'
import { useI18n } from '../i18n'
import { SidebarEdge } from '../shared/sidebar/SidebarEdge'
import type { SidebarControl } from '../shared/sidebar/useSidebar'
import { Content, type FrameProps } from './Content'
import { ResizeHandles } from './ResizeHandles'
import { useDragging, type Letting } from './useDragging'
import { useCloseOnEscape, useFocusOnPresence, useShut } from './windowKeys'
import { HEAD_HEIGHT, lowestBottom, placed, type Placed, type Viewport } from './windowPlace'
import { docked, floated, minimized, moved, resized, type WindowState } from './windowState'
import '../i18n/areas/talkWindow'

interface WhereProps {
  viewport: Viewport
  reserved: number
  /** The sidebar the window is while it is docked: how wide it was left, and the edge that changes it. */
  dock: SidebarControl
}

/** What a window that is let go becomes: docked at the right edge, or floating where it was let go (a docked one taken from the side floats). */
const letGo = (letting: Letting) => (state: WindowState): WindowState => (letting.kind === 'docked' ? docked(state) : floated(moved(state, letting.position)))

/**
 * Where a floating window is drawn: open, at its place and size; minimized, as its head alone with its top where the open window's top is, so that it stays where it was (and above the bar
 * at the foot of the page).
 */
function floatingStyle(shown: Placed, isMinimized: boolean, viewport: Viewport, reserved: number): CSSProperties {
  if (!isMinimized) return { right: shown.right, bottom: shown.bottom, width: shown.width, height: shown.height }
  const top = Math.max(0, Math.min(viewport.height - shown.bottom - shown.height, viewport.height - lowestBottom(reserved) - HEAD_HEIGHT))
  return { right: shown.right, top, width: shown.width }
}

const WINDOW_ID = 'talk-window'

/** The place the window takes at the right edge, drawn while it is held there: let go, it docks into it. */
const DockTarget = () => <div className="tw-dock-target" aria-hidden="true" />

/** Where the window was before it was picked up. */
const Ghost = ({ at }: { at: Placed }) => <div className="tw-ghost" style={{ right: at.right, bottom: at.bottom, width: at.width, height: at.height }} />

/**
 * The window beside the page: floating (moved by its head and made bigger or smaller by its edges) or docked at the right edge, and in either open or minimized to its head where it is.
 * Held by its head, it docks when it is let go at the right edge, and a docked one floats when its head is taken from the side.
 */
export function Frame(props: FrameProps & WhereProps) {
  const { t } = useI18n()
  const { state, change, viewport, reserved, takesFocus, dock } = props
  const at = placed(state.position, state.size, viewport, reserved)
  const isDocked = state.layout === 'docked'
  const isMinimized = state.presence === 'minimized'
  const dragging = useDragging({ at, viewport, reserved, isDocked }, (letting) => change(letGo(letting)))
  const [live, setLive] = useState<Placed | null>(null)
  const held = dragging.held
  const isShownDocked = isDocked && held === null
  const shown = live ?? held?.now ?? at
  const style = isShownDocked ? { width: dock.width } : floatingStyle(shown, isMinimized, viewport, reserved)
  const frame = useRef<HTMLElement>(null)
  useCloseOnEscape(frame, useShut(change, props.onChoosing), !isMinimized)
  useFocusOnPresence(frame, isMinimized, takesFocus)
  const classes = ['tw-window', isShownDocked ? 'is-docked' : 'is-floating', isMinimized ? 'is-minimized' : '', held === null ? '' : 'is-held'].filter((name) => name !== '').join(' ')
  const minimize = (): void => change(minimized)
  return (
    <>
      {held?.origin === undefined || held.origin === null ? null : <Ghost at={held.origin} />}
      {held?.isOverDock === true ? <DockTarget /> : null}
      <aside ref={frame} id={WINDOW_ID} tabIndex={-1} className={classes} style={style} aria-label={t.talkWindow.name}>
        <Content {...props} layout={state.layout} grip={dragging.grip} />
        {isShownDocked && !isMinimized ? <SidebarEdge sidebar={dock} controls={WINDOW_ID} onToggle={minimize} /> : null}
        {isShownDocked || isMinimized || held !== null ? null : (
          <ResizeHandles at={at} viewport={viewport} reserved={reserved} onLive={setLive} onResized={(made) => change((now) => resized(now, { right: made.right, bottom: made.bottom }, { width: made.width, height: made.height }))} />
        )}
      </aside>
    </>
  )
}
