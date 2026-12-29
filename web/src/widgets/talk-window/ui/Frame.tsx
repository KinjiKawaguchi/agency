import { useLayoutEffect, useRef, useState, type CSSProperties } from 'react'
import { useI18n } from '@/i18n'
import { SidebarEdge, type SidebarControl } from '@/shared/sidebar'
import { Content, type FrameProps } from './Content'
import { Pill } from './Pill'
import { ResizeHandles } from './ResizeHandles'
import { useDragging, type Letting } from '../model/useDragging'
import { useCloseOnEscape, useFocusOnPresence, useShut } from '../model/windowKeys'
import { EDGE, HEAD_HEIGHT, LEAST_WIDTH, OVER_BAR, placed, type Placed, type Viewport } from '../model/windowPlace'
import { docked, floated, minimized, moved, reopened, resized, type WindowState } from '../model/windowState'
import '@/i18n/areas/talkWindow'

/**
 * Tells the page how wide the window is docked (`--talk-docked-w`), for the place it docks into and the room it takes, and whether it is docked at its side now (`html[data-talk-docked]`),
 * so that the page leaves it that room.
 */
function useDockedMark(isDocked: boolean, width: number): void {
  useLayoutEffect(() => {
    const root = document.documentElement
    root.style.setProperty('--talk-docked-w', `${width}px`)
    return () => {
      root.style.removeProperty('--talk-docked-w')
    }
  }, [width])
  useLayoutEffect(() => {
    if (!isDocked) return undefined
    document.documentElement.setAttribute('data-talk-docked', '')
    return () => document.documentElement.removeAttribute('data-talk-docked')
  }, [isDocked])
}

interface Props extends FrameProps {
  viewport: Viewport
  reserved: number
  dock: SidebarControl
  isPhone: boolean
  focusPill: boolean
}

const WINDOW_ID = 'talk-window'
const letGo = (letting: Letting) => (state: WindowState): WindowState => (letting.kind === 'docked' ? docked(state) : floated(moved(state, letting.position)))

/** All shapes use the same four edges so they can move together. A floating head stays at the top of its open window. */
function bounds({ state, reserved, isPhone, dock, viewport }: Props, shown: Placed, isSide: boolean): CSSProperties {
  const bottom = `calc(var(--tabbar-h) + ${reserved + OVER_BAR}px)`
  if (state.presence === 'closed') return { right: EDGE, bottom, width: 124, height: 'var(--height-large)' }
  const small = state.presence === 'minimized'
  if (isPhone) return small
    ? { right: OVER_BAR, bottom, width: 'min(260px, 100% - 24px)', height: HEAD_HEIGHT }
    : { right: 0, bottom: 'var(--tabbar-h)', width: '100%', height: 'calc((100dvh - var(--tabbar-h)) * 0.86)' }
  if (isSide) return small
    ? { right: EDGE, bottom: viewport.height - EDGE - HEAD_HEIGHT, width: LEAST_WIDTH, height: HEAD_HEIGHT }
    : { right: 0, bottom: 0, width: dock.width, height: viewport.height }
  const { width, height, right } = shown
  return small ? { right, bottom: shown.bottom + height - HEAD_HEIGHT, width, height: HEAD_HEIGHT } : { right, bottom: shown.bottom, width, height }
}

/** Where a floating window was picked up, and where letting it go would dock it. */
function Targets({ held }: { held: ReturnType<typeof useDragging>['held'] }) {
  const at = held?.origin
  return (
    <>
      {at == null ? null : <div className="tw-ghost" style={{ right: at.right, bottom: at.bottom, width: at.width, height: at.height }} />}
      {held?.isOverDock ? <div className="tw-dock-target" aria-hidden="true" /> : null}
    </>
  )
}

/** One frame stays in place as the tab, window, sidebar, head or phone sheet. Only what can be read or pressed is mounted. */
export function Frame(props: Props) {
  const { t } = useI18n()
  const { state, change, viewport, reserved, takesFocus, dock, isPhone } = props
  const at = placed(state.position, state.size, viewport, reserved)
  const isDocked = state.layout === 'docked'
  const isOpen = state.presence === 'open'
  const isClosed = state.presence === 'closed'
  const { held, grip } = useDragging({ at, viewport, reserved, isDocked }, (letting) => change(letGo(letting)))
  const [live, setLive] = useState<Placed | null>(null)
  const isSide = isDocked && held === null && !isPhone
  useDockedMark(isOpen && isSide, dock.width)
  const style = bounds(props, live ?? held?.now ?? at, isSide)
  const frame = useRef<HTMLDivElement>(null)
  useCloseOnEscape(frame, useShut(change, props.onChoosing), isOpen)
  useFocusOnPresence(frame, state.presence, takesFocus)
  const role = isClosed ? undefined : isPhone ? (isOpen ? 'dialog' : 'region') : 'complementary'
  const shape = isClosed ? 'is-closed' : isPhone ? 'tw-sheet' : isSide ? 'tw-window is-docked' : 'tw-window is-floating'
  const classes = ['tw-frame', shape, state.presence === 'minimized' && 'is-minimized', (held !== null || live !== null) && 'is-held'].filter(Boolean).join(' ')
  const minimize = (): void => change(minimized)
  return (
    <>
      <Targets held={held} />
      {isPhone && isOpen ? <div className="tw-scrim" role="presentation" onClick={minimize} /> : null}
      <div ref={frame} id={WINDOW_ID} tabIndex={isClosed ? undefined : -1} className={classes} style={style}
        role={role} aria-modal={role === 'dialog' || undefined} aria-label={isClosed ? undefined : t.talkWindow.name}>
        {isClosed ? <Pill takesFocus={props.focusPill} onPress={() => change(reopened)} /> : (
          <div className="tw-inside" style={{ width: style.width, height: style.height }}>
            <Content {...props} layout={isPhone ? null : state.layout} grip={isPhone ? null : grip} />
          </div>
        )}
        {isSide && isOpen ? <SidebarEdge sidebar={dock} controls={WINDOW_ID} onToggle={minimize} /> : null}
        {isPhone || isSide || !isOpen || held !== null ? null : (
          <ResizeHandles at={at} viewport={viewport} reserved={reserved} onLive={setLive} onResized={(made) => change((now) => resized(now, { right: made.right, bottom: made.bottom }, { width: made.width, height: made.height }))} />
        )}
      </div>
    </>
  )
}
