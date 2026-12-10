import { useCallback, useSyncExternalStore } from 'react'
import { FIRST, parseState, serializeState, type WindowState } from './windowState'

/** What the window keeps, for each account, in this browser. It is not sent to the node. */
const keyOf = (account: string): string => `agency.talk.window.${account}`

const listeners = new Set<() => void>()
/** What was kept where the browser keeps nothing (storage refused), so that it holds until the page is closed. */
const unstored = new Map<string, string>()

function rawOf(account: string): string | null {
  try {
    return window.localStorage.getItem(keyOf(account))
  } catch {
    return unstored.get(keyOf(account)) ?? null
  }
}

function write(account: string, state: WindowState): void {
  const raw = serializeState(state)
  try {
    window.localStorage.setItem(keyOf(account), raw)
  } catch {
    unstored.set(keyOf(account), raw)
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

/** The state is a new object for each read; the stored text is what stays the same until it changes, so that is what is compared. */
const parsedOf = new Map<string, WindowState>()
function stateOf(raw: string | null): WindowState {
  if (raw === null) return FIRST
  const known = parsedOf.get(raw)
  if (known !== undefined) return known
  const parsed = parseState(raw)
  parsedOf.clear()
  parsedOf.set(raw, parsed)
  return parsed
}

/** The window's state of an account (every device that has not used the window has the closed one) and the way to change it. Nobody's state is kept for an account not read yet. */
export function useWindowState(account: string | undefined): [WindowState, (change: (state: WindowState) => WindowState) => void] {
  const raw = useSyncExternalStore(subscribe, () => (account === undefined ? null : rawOf(account)), () => null)
  const state = stateOf(raw)
  const change = useCallback(
    (how: (state: WindowState) => WindowState): void => {
      if (account !== undefined) write(account, how(stateOf(rawOf(account))))
    },
    [account],
  )
  return [state, change]
}
