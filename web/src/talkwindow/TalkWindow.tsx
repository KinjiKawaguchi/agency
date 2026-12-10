import { useCallback, useEffect, useRef, type CSSProperties, type RefObject } from 'react'
import { useApi } from '../api/context'
import { conversationsQuery } from '../api/queries'
import { useI18n } from '../i18n'
import { useRead } from '../reading/useRead'
import { useMediaQuery } from '../shared/useMediaQuery'
import { useReservedBottom } from '../shared/reservedBottom'
import { AgentList } from '../talk/AgentList'
import { ConversationPage } from '../talk/ConversationPage'
import type { TalkAccess } from '../talk/useTalkAccess'
import { Pill } from './Pill'
import { useDragging } from './useDragging'
import { useViewport } from './useViewport'
import { WindowHead } from './WindowHead'
import { EDGE, OVER_BAR, placed } from './windowPlace'
import { closed, docked, floated, isSamePlace, minimized, moved, opened, reopened, type Place, type WindowState } from './windowState'
import './talkwindow.css'
import '../i18n/areas/talkWindow'
import '../i18n/areas/talk'

/** The width below which the page has the bar of the entries at the foot (shell.css): there is no room beside the page, so the window is a sheet and not a window. */
const PHONE = '(max-width: 719px)'

/** How often the list is read again while the window is a tab: the count it shows is the node's, and nothing else reads the list then. */
const TAB_READ_MS = 30_000

type Available = Extract<TalkAccess, { status: 'available' }>

interface WindowProps {
  access: Available
  state: WindowState
  change: (how: (state: WindowState) => WindowState) => void
  isChoosing: boolean
  onChoosing: (isChoosing: boolean) => void
}

/** Tells the page that a window is docked at its side (`html[data-talk-docked]`), so that the page leaves it the room. */
function useDockedMark(isDocked: boolean): void {
  useEffect(() => {
    if (!isDocked) return undefined
    document.documentElement.setAttribute('data-talk-docked', '')
    return () => document.documentElement.removeAttribute('data-talk-docked')
  }, [isDocked])
}

/**
 * The talk window: the conversation that stays on every page. Open, it floats at the bottom right (and is moved by its head), or is docked at the side, or on a phone is a sheet from
 * below; minimized, it is a tab with the other party's name and their replies not read yet; closed, it is a tab that says only "Talk". It keeps above the bar of the inbox's sign
 * buttons. Escape closes it.
 */
export function TalkWindow({ access, state, change, isChoosing, onChoosing }: WindowProps) {
  const isPhone = useMediaQuery(PHONE)
  const api = useApi()
  const viewport = useViewport()
  const reserved = useReservedBottom()
  const isOpen = state.presence === 'open'
  // Nothing else reads the list while the window is a tab, and the tab carries a count that the node gives.
  useRead({ ...conversationsQuery(api), refetchInterval: isOpen ? false : TAB_READ_MS })
  const agent = access.list.agents.find((one) => isSamePlace(one, state.place))
  const wasOpen = useRef(isOpen)
  const cameFromOpen = wasOpen.current && !isOpen
  // A window that is found open when the page is loaded was left open, not opened: it does not take the keyboard from the page.
  const isRestored = useRef(isOpen)
  useEffect(() => {
    wasOpen.current = isOpen
    if (!isOpen) isRestored.current = false
  }, [isOpen])
  useDockedMark(isOpen && state.layout === 'docked' && !isPhone)
  const lowest = reserved > 0 ? reserved + OVER_BAR : EDGE
  if (!isOpen) {
    const style: CSSProperties = { bottom: `calc(var(--tabbar-h) + ${lowest}px)` }
    return <Pill agent={state.presence === 'minimized' ? agent : undefined} style={style} takesFocus={cameFromOpen} onPress={() => change(reopened)} />
  }
  const pick = (place: Place): void => {
    change((now) => opened(now, place))
    onChoosing(false)
  }
  const frame = { access, state, change, isChoosing, onChoosing, pick }
  const takesFocus = !isRestored.current
  return isPhone ? <Sheet {...frame} takesFocus={takesFocus} /> : <Frame {...frame} takesFocus={takesFocus} viewport={viewport} reserved={reserved} />
}

interface FrameProps extends WindowProps {
  pick: (place: Place) => void
}

/** What is in the window, whatever its shape: the head, and the conversation or the choice of one. */
function Content({ access, state, change, isChoosing, onChoosing, pick, layout, grip }: FrameProps & Pick<Parameters<typeof WindowHead>[0], 'layout' | 'grip'>) {
  const agent = access.list.agents.find((one) => isSamePlace(one, state.place))
  // With no conversation kept there is nothing to show but the choice.
  const isListed = isChoosing || state.place === null
  const place = state.place
  return (
    <>
      <WindowHead
        agent={agent}
        isChoosing={isListed}
        canGoBack={place !== null}
        layout={layout}
        grip={grip}
        onChoose={() => onChoosing(true)}
        onBack={() => onChoosing(false)}
        onLayout={() => change((now) => (now.layout === 'floating' ? docked(now) : floated(now)))}
        onMinimize={() => change(minimized)}
        onClose={() => {
          change(closed)
          onChoosing(false)
        }}
      />
      {/* Each view scrolls from its own top: a conversation read to its end does not leave the choice scrolled to where that was. */}
      <div className="tw-body" key={isListed || place === null ? 'choice' : `${place.org}/${place.team}/${place.talkWith}`}>
        {isListed || place === null ? (
          <AgentList access={access} onChoose={(chosen) => pick({ org: chosen.org, team: chosen.team, talkWith: chosen.talkWith })} />
        ) : (
          <ConversationPage org={place.org} team={place.team} talkWith={place.talkWith} isInWindow />
        )}
      </div>
    </>
  )
}

/** Closes the window, and leaves the choice of a conversation (so that it opens on its conversation again). */
function useShut({ change, onChoosing }: Pick<FrameProps, 'change' | 'onChoosing'>): () => void {
  return useCallback(() => {
    change(closed)
    onChoosing(false)
  }, [change, onChoosing])
}

/**
 * Escape closes the window, pressed in it or where nothing has the keyboard (the page is idle). Pressed in another part of the page, it is that part's: a field or a sheet that has the
 * keyboard takes it, and so does anything that already answered it (a key that is taken is not a close).
 */
function useCloseOnEscape(inside: RefObject<HTMLElement | null>, close: () => void): void {
  useEffect(() => {
    const onKey = (event: globalThis.KeyboardEvent): void => {
      if (event.key !== 'Escape' || event.isComposing || event.defaultPrevented) return
      const target = event.target
      const isIdle = target === document.body || target === document.documentElement
      if (isIdle || (target instanceof Node && inside.current?.contains(target) === true)) close()
    }
    document.addEventListener('keydown', onKey)
    return () => document.removeEventListener('keydown', onKey)
  }, [inside, close])
}

function Frame(props: FrameProps & { takesFocus: boolean; viewport: { width: number; height: number }; reserved: number }) {
  const { t } = useI18n()
  const { state, change, viewport, reserved } = props
  const at = placed(state.position, viewport, reserved)
  const dragging = useDragging(at, viewport, reserved, (position) => change((now) => moved(now, position)))
  const isDocked = state.layout === 'docked'
  const shown = dragging.held?.now ?? at
  const style: CSSProperties | undefined = isDocked ? undefined : { right: shown.right, bottom: shown.bottom, width: shown.width, height: shown.height }
  const frame = useRef<HTMLElement>(null)
  useCloseOnEscape(frame, useShut(props))
  const { takesFocus } = props
  useEffect(() => {
    // Opened from a tab or from a button of a page: what the keyboard was on is behind it, so it goes to the window.
    if (takesFocus) frame.current?.focus()
  }, [takesFocus])
  return (
    <>
      {dragging.held === null ? null : <div className="tw-ghost" style={{ right: dragging.held.origin.right, bottom: dragging.held.origin.bottom, width: dragging.held.origin.width, height: dragging.held.origin.height }} />}
      <aside ref={frame} tabIndex={-1} className={`tw-window ${isDocked ? 'is-docked' : 'is-floating'}`} style={style} aria-label={t.talkWindow.name}>
        <Content {...props} layout={state.layout} grip={isDocked ? null : dragging.grip} />
      </aside>
    </>
  )
}

/** On a phone: a sheet from below that stops short of the bar of the entries, over a veil that minimizes it. */
function Sheet(props: FrameProps & { takesFocus: boolean }) {
  const { t } = useI18n()
  const sheet = useRef<HTMLElement>(null)
  useCloseOnEscape(sheet, useShut(props))
  const { takesFocus } = props
  useEffect(() => {
    if (takesFocus) sheet.current?.focus()
  }, [takesFocus])
  return (
    <>
      <div className="tw-scrim" role="presentation" onClick={() => props.change(minimized)} />
      <section ref={sheet} tabIndex={-1} className="tw-sheet" role="dialog" aria-modal="true" aria-label={t.talkWindow.name}>
        <span className="tw-handle" aria-hidden="true" />
        <Content {...props} layout={null} grip={null} />
      </section>
    </>
  )
}
