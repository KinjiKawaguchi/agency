// When a page that is rendered against a node has finished: every answer it asked for is there and drawn. The answers are counted, because not every place that waits for one
// says so: a bar in a line of text has no `aria-busy`.

type Handle = (request: Request) => Promise<Response>

/** The calls a page makes: the paths it asked for, how many calls it made, and the paths that have no answer yet. */
export interface Calls {
  paths: ReadonlySet<string>
  made: () => number
  waiting: () => readonly string[]
}

/** Follows the calls that go through `handle`. */
export function followCalls(handle: Handle): Calls & { handle: Handle } {
  const paths = new Set<string>()
  const open = new Map<number, string>()
  let made = 0
  return {
    paths,
    made: () => made,
    waiting: () => [...open.values()],
    handle: async (request) => {
      const path = new URL(request.url, 'http://mock.local').pathname
      made += 1
      const call = made
      paths.add(path)
      open.set(call, path)
      try {
        return await handle(request)
      } finally {
        open.delete(call)
      }
    },
  }
}

const TURN_MS = 25
/** How many turns in a row must bring nothing new. Turns and not only time: on a busy machine 200 ms can go by in one turn, in which the page drew nothing. */
const QUIET_TURNS = 8
/** How long a page may go on saying that it is busy, or not ask for the wanted path, with every answer there: some pages do for good. */
const BUSY_MS = 3000
/** How long an answer of the node may take. */
export const ANSWER_MS = 10_000

const isBusy = (): boolean => document.querySelector('[aria-busy="true"]') !== null

/**
 * Waits until every call has its answer and, for a short while after, nothing on the page is busy and no new call is made; with `wanted`, not before that path was asked for.
 * A page that stays busy is waited for `BUSY_MS`. An answer that does not come in `ANSWER_MS` is an error that names its path: what is on the page then is not what it says when it is done.
 */
// Measured with `performance.now()`, not `Date.now()`: a test may stop the date, and the waits must still end.
export async function settle(calls: Calls, wanted?: string): Promise<void> {
  const start = performance.now()
  let seen = calls.made()
  let sinceAnswers = 0
  let quiet = 0
  for (;;) {
    await new Promise((resolve) => setTimeout(resolve, TURN_MS))
    const waiting = calls.waiting()
    const isAnswered = waiting.length === 0 && calls.made() === seen
    seen = calls.made()
    sinceAnswers = isAnswered ? sinceAnswers + 1 : 0
    quiet = isAnswered && !isBusy() ? quiet + 1 : 0
    const spent = performance.now() - start
    if (quiet >= QUIET_TURNS && (wanted === undefined || calls.paths.has(wanted))) return
    if (spent >= BUSY_MS && sinceAnswers >= QUIET_TURNS) return
    if (spent >= ANSWER_MS && waiting.length > 0) throw new Error(`no answer in ${ANSWER_MS} ms: ${[...new Set(waiting)].join(', ')}`)
  }
}
