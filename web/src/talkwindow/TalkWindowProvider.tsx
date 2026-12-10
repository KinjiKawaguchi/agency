import { Component, createContext, lazy, Suspense, useContext, useMemo, useState, type ReactNode } from 'react'
import { useRouterState } from '@tanstack/react-router'
import { useApi } from '../api/context'
import { meQuery } from '../api/queries'
import { completeOf } from '../reading/reading'
import { useRead } from '../reading/useRead'
import { useTalkAccess } from '../talk/useTalkAccess'
import { opened, type Place } from './windowState'
import { useWindowState } from './windowStore'

/** What a screen does with the talk window. It is none where there is no window: on the talk page, which has the conversation itself, and for anyone who has no conversations to talk in. */
export interface TalkWindowControl {
  /** Opens the conversation of a place in the window, whatever state the window was in. */
  open: (place: Place) => void
}

const Control = createContext<TalkWindowControl | null>(null)

/** The talk window's control, or none where a screen has to open the conversation's page instead. */
export const useTalkWindow = (): TalkWindowControl | null => useContext(Control)

/** The window's own files are fetched after the first screen, not with it: the conversation it holds is the talk page's. */
class WindowLoadFailed extends Error {}

const TalkWindow = lazy(() =>
  import('./TalkWindow').then(
    (module) => ({ default: module.TalkWindow }),
    (reason: unknown) => {
      throw new WindowLoadFailed('The talk window could not be loaded', { cause: reason })
    },
  ),
)

/** A window that could not be fetched is left out, and the pages (the talk page included) go on as they were: this keeps only that failure, and lets any other one through. */
class LeftOutWhenNotLoaded extends Component<{ children: ReactNode }, { isLeftOut: boolean }> {
  state = { isLeftOut: false }

  static getDerivedStateFromError(error: unknown): { isLeftOut: boolean } {
    if (error instanceof WindowLoadFailed) return { isLeftOut: true }
    throw error
  }

  render(): ReactNode {
    return this.state.isLeftOut ? null : this.props.children
  }
}

const isTalkPage = (path: string): boolean => path === '/talk' || path.startsWith('/talk/')

/**
 * Holds the window's state for the account and draws the window beside the page it is on. The window is on every page but the talk page, for an account the node lists conversations for.
 * What the state keeps (the conversation, how it is shown, where it was moved to) is kept in this browser for the account, so a page change or a new visit finds it as it was.
 */
export function TalkWindowProvider({ children }: { children: ReactNode }) {
  const api = useApi()
  const me = completeOf(useRead(meQuery(api)))
  const access = useTalkAccess()
  const path = useRouterState({ select: (state) => state.location.pathname })
  const [state, change] = useWindowState(me?.account.id)
  // Choosing is a view of the open window, which a page change does not end and a new visit does not keep.
  const [isChoosing, setIsChoosing] = useState(false)
  // The one place that says whether there is a window: with the list of conversations it holds, or none.
  const offered = me !== undefined && !isTalkPage(path) && access.status === 'available' ? access : null
  const control = useMemo<TalkWindowControl>(
    () => ({
      open: (place) => {
        change((now) => opened(now, place))
        setIsChoosing(false)
      },
    }),
    [change],
  )
  return (
    <Control.Provider value={offered === null ? null : control}>
      {children}
      {offered === null ? null : (
        <LeftOutWhenNotLoaded>
          <Suspense fallback={null}>
            <TalkWindow access={offered} state={state} change={change} isChoosing={isChoosing} onChoosing={setIsChoosing} />
          </Suspense>
        </LeftOutWhenNotLoaded>
      )}
    </Control.Provider>
  )
}
