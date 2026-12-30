import { useLayoutEffect, useSyncExternalStore } from 'react'

/** What a part of the page on screen says by itself, so that the line at the top of the pane does not say it a second time. */
export type Said = 'teams' | 'node' | 'registration'

let said: Readonly<Record<Said, number>> = { teams: 0, node: 0, registration: 0 }
const listeners = new Set<() => void>()

const change = (kind: Said, by: 1 | -1): void => {
  said = { ...said, [kind]: said[kind] + by }
  for (const listener of listeners) listener()
}

const subscribe = (listener: () => void): (() => void) => {
  listeners.add(listener)
  return () => void listeners.delete(listener)
}

/** Says, for as long as `isSaid`, that this part of the page says it: `teams` for which teams could not be read, `node` for a node that cannot be reached. */
export function useSaysHere(kind: Said, isSaid: boolean): void {
  // Before the paint: the line at the top takes room, and must not come or go a frame after what was drawn under it.
  useLayoutEffect(() => {
    if (!isSaid) return undefined
    change(kind, 1)
    return () => change(kind, -1)
  }, [kind, isSaid])
}

export const useSaidByPage = (): Readonly<Record<Said, number>> => useSyncExternalStore(subscribe, () => said)
