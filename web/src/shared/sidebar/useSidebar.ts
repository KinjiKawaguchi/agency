import { useCallback, useSyncExternalStore } from 'react'
import { useKeptSidebar } from './sidebarStore'
import { widthWithin, type SidebarSpec } from './sidebarState'

const subscribeToResize = (listener: () => void): (() => void) => {
  window.addEventListener('resize', listener)
  return () => window.removeEventListener('resize', listener)
}

/** How wide the browser's window is, and when it changes. */
const useWindowWidth = (): number => useSyncExternalStore(subscribeToResize, () => window.innerWidth, () => window.innerWidth)

/** A sidebar as it is drawn: whether it is hidden, its width brought into the window's range, and the ways to change both, which are kept in this browser. */
export interface SidebarControl {
  spec: SidebarSpec
  isHidden: boolean
  width: number
  windowWidth: number
  setHidden: (isHidden: boolean) => void
  setWidth: (width: number) => void
}

/** The sidebar of a spec, as this browser kept it. */
export function useSidebar(spec: SidebarSpec): SidebarControl {
  const [kept, change] = useKeptSidebar(spec)
  const windowWidth = useWindowWidth()
  const setHidden = useCallback((isHidden: boolean) => change((now) => (now.isHidden === isHidden ? now : { ...now, isHidden })), [change])
  const setWidth = useCallback((width: number) => change((now) => ({ ...now, width: widthWithin(spec, width, window.innerWidth) })), [change, spec])
  return { spec, isHidden: kept.isHidden, width: widthWithin(spec, kept.width, windowWidth), windowWidth, setHidden, setWidth }
}
