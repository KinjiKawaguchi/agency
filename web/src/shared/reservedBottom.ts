import { useEffect, useSyncExternalStore, type RefObject } from 'react'

/**
 * What sticks to the foot of the page and must not be covered by what floats over it: the foot of the inbox's comments, where one is written. Each such bar says how high it is while it is drawn, and a
 * floating window or a pill keeps above the highest.
 */
const heights = new Map<symbol, number>()
const listeners = new Set<() => void>()
let reserved = 0

function publish(): void {
  const next = Math.max(0, ...heights.values())
  if (next === reserved) return
  reserved = next
  for (const listener of listeners) listener()
}

const subscribe = (listener: () => void): (() => void) => {
  listeners.add(listener)
  return () => {
    listeners.delete(listener)
  }
}

/** How high the bars that stick to the foot of the page are, in pixels: 0 when there is none. */
export const useReservedBottom = (): number => useSyncExternalStore(subscribe, () => reserved, () => 0)

/** Says how high this bar is for as long as it is drawn (and when its height changes). */
export function useReserveBottom(bar: RefObject<HTMLElement | null>): void {
  useEffect(() => {
    const element = bar.current
    if (element === null) return undefined
    const mine = Symbol('bar')
    const measure = (): void => {
      heights.set(mine, element.getBoundingClientRect().height)
      publish()
    }
    measure()
    const observer = typeof ResizeObserver === 'undefined' ? undefined : new ResizeObserver(measure)
    observer?.observe(element)
    return () => {
      observer?.disconnect()
      heights.delete(mine)
      publish()
    }
  }, [bar])
}
