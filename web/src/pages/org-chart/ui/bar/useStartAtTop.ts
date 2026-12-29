import { useLayoutEffect, useRef, type RefObject } from 'react'

const PHONE = '(max-width: 719px)'

/**
 * What is opened begins at its start, wherever the one before it was left: in the pane, which goes on scrolling for the next page, and on a phone in the window. `opened` names the page and its tab,
 * and `step` is the place in the browser's history: on a phone a step back leaves the window to the browser, which puts it where it was.
 */
export function useStartAtTop(opened: string | undefined, step: number): RefObject<HTMLDivElement | null> {
  const pane = useRef<HTMLDivElement>(null)
  const last = useRef<{ opened: string | undefined; step: number }>({ opened: undefined, step })
  useLayoutEffect(() => {
    const was = last.current
    last.current = { opened, step }
    if (opened === undefined || opened === was.opened) return
    const isPhone = window.matchMedia?.(PHONE).matches === true
    if (isPhone && step < was.step) return
    const scroller = isPhone ? document.documentElement : pane.current
    if (scroller !== null) scroller.scrollTop = 0
  }, [opened, step])
  return pane
}
