import { useCallback, useLayoutEffect, useState } from 'react'
import { flushSync } from 'react-dom'
import { useMediaQuery } from '../useMediaQuery'
import { useEscape } from './useEscape'

/** The two parts of a page that can take the whole window: its list (a tree, say), and what is open beside it. */
export type Pane = 'list' | 'page'

export interface Whole {
  whole: Pane | undefined
  toggle: (pane: Pane) => void
  leave: () => void
}

const PHONE = '(max-width: 719px)'
const STILL = '(prefers-reduced-motion: reduce)'

/** The move that is drawn now, so that one that is cut short takes nothing from the one after it. */
let latest: object | undefined

/** Makes a change of the layout as one smooth move of the two panes, where the browser can and the viewer has not asked for stillness. */
function moveTo(change: () => void): void {
  const isStill = typeof window.matchMedia === 'function' && window.matchMedia(STILL).matches
  if (isStill || typeof document.startViewTransition !== 'function') return change()
  const root = document.documentElement
  // The panes have a name of their own only while they move: a name for good would cut each of them off from what is drawn over it.
  root.dataset.wholeMoves = ''
  const move = document.startViewTransition(() => flushSync(change))
  latest = move
  const end = (): void => {
    if (latest === move) delete root.dataset.wholeMoves
  }
  // A move that is cut short is no failure: the change itself is made.
  move.ready.catch(() => undefined)
  move.finished.then(end, end)
}

/**
 * Which part of the page has the whole window, if either does. The main menu steps aside while one does (whole.css); the name of the home node, a notice over the page and the talk window stay. A phone shows one part at a
 * time as it is, so there is none there; and what is open beside the list gives the window back when it is closed.
 */
export function useWhole(isPageOpen: boolean): Whole {
  const [asked, setAsked] = useState<Pane>()
  if (asked === 'page' && !isPageOpen) setAsked(undefined)
  const isPhone = useMediaQuery(PHONE)
  const whole = isPhone ? undefined : asked
  const leave = useCallback(() => moveTo(() => setAsked(undefined)), [])
  const toggle = (pane: Pane): void => moveTo(() => setAsked(whole === pane ? undefined : pane))
  useEscape(whole !== undefined, leave)
  useLayoutEffect(() => {
    if (whole === undefined) return undefined
    const root = document.documentElement
    root.dataset.whole = whole
    return () => {
      delete root.dataset.whole
    }
  }, [whole])
  return { whole, toggle, leave }
}
