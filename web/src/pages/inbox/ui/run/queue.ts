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

/**
 * Leaves the open one for last and goes on to the first that waits. Taken from the beginning, and not from where the open one stood, each that waits is open once before one comes again,
 * and so is one that came back meanwhile. The queue is as it was where no other waits.
 */
export function skipIn(queue: Queue, isWaiting: (key: string) => boolean): Queue {
  const open = openIn(queue, isWaiting)
  if (open === undefined) return queue
  const left = lastIn(queue, open)
  const next = left.order.find(isWaiting)
  return next === open ? queue : { ...left, at: next }
}
