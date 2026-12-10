import { PROBE_WAIT_MS, THREAD_STALL_MS } from './pageLimits'

// A page that hangs freezes only its frame, and that holds only where the browser runs the frame on a thread of its own. The page is sent only when that is so, and the browser is asked rather than
// assumed: the relay keeps its own thread busy for a moment while this one is timed, and a thread that stood still meanwhile is the same thread.

/** The engines whose behavior under the page's attempts is measured, in the tests that every change to the relay runs. A page draws with its scripts off in any other. */
export function isMeasuredEngine(userAgent: string): boolean {
  return /\bChrome\/\d/.test(userAgent) && !/\bFirefox\//.test(userAgent)
}

/** The longest time between two turns of this thread while `pending` has not settled. A message channel is used and not a timer: a tab in the background has its timers slowed, and its messages not. */
export function longestStall(pending: Promise<unknown>): Promise<number> {
  return new Promise((resolve) => {
    const channel = new MessageChannel()
    let isOver = false
    let last = performance.now()
    let longest = 0
    void pending.finally(() => {
      isOver = true
    })
    channel.port1.onmessage = () => {
      const now = performance.now()
      longest = Math.max(longest, now - last)
      last = now
      if (!isOver) return channel.port2.postMessage(0)
      channel.port1.close()
      resolve(longest)
    }
    channel.port2.postMessage(0)
  })
}

/**
 * Whether the relay's thread is not this one: `ask` has the relay keep its thread busy and resolves when it says it is done (or never, which is an answer too: after PROBE_WAIT_MS it is no).
 */
export async function isThreadApart(ask: () => Promise<void>): Promise<boolean> {
  let timer: ReturnType<typeof setTimeout> | undefined
  const silence = new Promise<void>((_, reject) => {
    timer = setTimeout(() => reject(new Error('no answer')), PROBE_WAIT_MS)
  })
  const done = Promise.race([ask(), silence]).finally(() => clearTimeout(timer))
  const stall = longestStall(done.catch(() => undefined))
  const isAnswered = await done.then(
    () => true,
    () => false,
  )
  return isAnswered && (await stall) < THREAD_STALL_MS
}
