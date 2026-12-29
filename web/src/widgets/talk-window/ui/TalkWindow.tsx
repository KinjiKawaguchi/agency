import { useEffect, useRef, type CSSProperties } from 'react'
import { useApi } from '@/api/context'
import { conversationsQuery } from '@/api/queries'
import type { Place } from '@/entities/conversation'
import { useRead } from '@/reading/useRead'
import { useMediaQuery } from '@/shared/useMediaQuery'
import { whenIdle } from '@/shared/lib/loading'
import { useReservedBottom } from '@/shared/reservedBottom'
import { SIDEBARS, useSidebar } from '@/shared/sidebar'
import type { WindowProps } from './Content'
import { Frame } from './Frame'
import { agentList } from './parts'
import { Pill } from './Pill'
import { Sheet } from './Sheet'
import { useViewport } from '../model/useViewport'
import { lowestBottom } from '../model/windowPlace'
import { opened, reopened } from '../model/windowState'
import './talkwindow.css'
import '@/i18n/areas/talkWindow'
import '@/i18n/areas/talk'

/** The width below which the page has the bar of the entries at the foot (shell.css): there is no room beside the page, so the window is a sheet and not a window. */
const PHONE = '(max-width: 719px)'

/** How often the list is read again while the window is minimized or closed: the count its head shows is the node's, and nothing else reads the list then. */
const TAB_READ_MS = 30_000

/**
 * Tells the page how wide the window is docked (`--talk-docked-w`), for the place it docks into and the room it takes, and whether it is docked at its side now (`html[data-talk-docked]`),
 * so that the page leaves it that room.
 */
function useDockedMark(isDocked: boolean, width: number): void {
  useEffect(() => {
    const root = document.documentElement
    root.style.setProperty('--talk-docked-w', `${width}px`)
    return () => {
      root.style.removeProperty('--talk-docked-w')
    }
  }, [width])
  useEffect(() => {
    if (!isDocked) return undefined
    document.documentElement.setAttribute('data-talk-docked', '')
    return () => document.documentElement.removeAttribute('data-talk-docked')
  }, [isDocked])
}

/**
 * The talk window: the conversation that stays on every page. Open, it floats at the bottom right (moved by its head, made bigger or smaller by its edges), or is docked at the side, or on
 * a phone is a sheet from below; minimized, it is its head alone where it was, with the other party's name and their replies not read yet; closed, it is a tab that says only "Talk". It
 * keeps above the bar of the inbox's sign buttons. Escape closes it.
 */
export function TalkWindow({ access, state, change, isChoosing, onChoosing }: WindowProps) {
  const isPhone = useMediaQuery(PHONE)
  const api = useApi()
  const viewport = useViewport()
  const reserved = useReservedBottom()
  const isOpen = state.presence === 'open'
  const isClosed = state.presence === 'closed'
  // The choice of a conversation is fetched once the window stands, so that it is here before it is asked for, though the connection may be gone by then.
  useEffect(() => whenIdle(() => void agentList.load().catch(() => undefined)), [])
  // Nothing else reads the list while the window is minimized or closed, and its head carries a count that the node gives.
  useRead({ ...conversationsQuery(api), refetchInterval: isOpen ? false : TAB_READ_MS })
  const wasClosed = useRef(isClosed)
  const cameFromWindow = !wasClosed.current && isClosed
  // A window that is found open when the page is loaded was left open, not opened: it does not take the keyboard from the page.
  const isRestored = useRef(isOpen)
  useEffect(() => {
    wasClosed.current = isClosed
    if (isClosed) isRestored.current = false
  }, [isClosed])
  // A minimized docked window is its head alone: the page has its room back.
  const dock = useSidebar(SIDEBARS.talk)
  useDockedMark(isOpen && state.layout === 'docked' && !isPhone, dock.width)
  const lowest = lowestBottom(reserved)
  if (isClosed) {
    const style: CSSProperties = { bottom: `calc(var(--tabbar-h) + ${lowest}px)` }
    return <Pill style={style} takesFocus={cameFromWindow} onPress={() => change(reopened)} />
  }
  const pick = (place: Place): void => {
    change((now) => opened(now, place))
    onChoosing(false)
  }
  const frame = { access, state, change, isChoosing, onChoosing, pick, takesFocus: !isRestored.current }
  return isPhone ? <Sheet {...frame} lowest={lowest} /> : <Frame {...frame} viewport={viewport} reserved={reserved} dock={dock} />
}
