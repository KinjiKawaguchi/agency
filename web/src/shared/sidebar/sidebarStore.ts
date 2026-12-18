import { useCallback, useSyncExternalStore } from 'react'
import { parseSidebar, serializeSidebar, type SidebarName, type SidebarSpec, type SidebarState } from './sidebarState'

/** Where a sidebar's state is kept in this browser. It is not sent to the node. */
export const keyOf = (name: SidebarName): string => `agency.sidebar.${name}`

const listeners = new Set<() => void>()
/** What was kept where the browser keeps nothing (storage refused), so that it holds until the page is closed. */
const unstored = new Map<string, string>()

function rawOf(name: SidebarName): string | null {
  try {
    return window.localStorage.getItem(keyOf(name))
  } catch {
    return unstored.get(keyOf(name)) ?? null
  }
}

function write(name: SidebarName, state: SidebarState): void {
  const raw = serializeSidebar(state)
  try {
    window.localStorage.setItem(keyOf(name), raw)
  } catch {
    unstored.set(keyOf(name), raw)
  }
  for (const listener of listeners) listener()
}

const subscribe = (listener: () => void): (() => void) => {
  listeners.add(listener)
  window.addEventListener('storage', listener)
  return () => {
    listeners.delete(listener)
    window.removeEventListener('storage', listener)
  }
}

/** The state is a new object for each read; the kept text is what stays the same until it changes, so each sidebar's last parse is kept with the text it came from. */
const parsedOf = new Map<SidebarName, { raw: string | null; state: SidebarState }>()
function stateOf(spec: SidebarSpec, raw: string | null): SidebarState {
  const known = parsedOf.get(spec.name)
  if (known !== undefined && known.raw === raw) return known.state
  const state = parseSidebar(spec, raw)
  parsedOf.set(spec.name, { raw, state })
  return state
}

/** A sidebar's state as it is kept (unclamped: the window's width clamps it where it is drawn), and the way to change it. */
export function useKeptSidebar(spec: SidebarSpec): [SidebarState, (change: (state: SidebarState) => SidebarState) => void] {
  const raw = useSyncExternalStore(subscribe, () => rawOf(spec.name), () => null)
  const state = stateOf(spec, raw)
  const change = useCallback((how: (state: SidebarState) => SidebarState): void => write(spec.name, how(stateOf(spec, rawOf(spec.name)))), [spec])
  return [state, change]
}
