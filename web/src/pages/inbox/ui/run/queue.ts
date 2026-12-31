/** The requests that are gone through one after another: every one that waited as it began, in the order the list had, and the one that is open. */
export interface Queue {
  order: readonly string[]
  at: string | undefined
}

export const queueOf = (keys: readonly string[]): Queue => ({ order: keys, at: keys[0] })

/** The next that still waits after a place of the order, coming round to its beginning; none where no other waits. */
export function nextAfter(order: readonly string[], at: string | undefined, isWaiting: (key: string) => boolean): string | undefined {
  const place = at === undefined ? -1 : order.indexOf(at)
  return [...order.slice(place + 1), ...order.slice(0, Math.max(0, place))].find(isWaiting)
}

/** The one that is open: the one it stood at while that waits, and else the next that does. */
export const openIn = ({ order, at }: Queue, isWaiting: (key: string) => boolean): string | undefined => (at !== undefined && isWaiting(at) ? at : nextAfter(order, at, isWaiting))

/** The same queue with one of its requests as the last. */
export const lastIn = (queue: Queue, key: string): Queue => ({ ...queue, order: [...queue.order.filter((one) => one !== key), key] })

/** Leaves the open one for last and goes on to the next. The queue is as it was where no other waits. */
export function skipIn(queue: Queue, isWaiting: (key: string) => boolean): Queue {
  const open = openIn(queue, isWaiting)
  const next = nextAfter(queue.order, open, isWaiting)
  if (open === undefined || next === undefined) return queue
  return { ...lastIn(queue, open), at: next }
}
