import { useQueryClient } from '@tanstack/react-query'
import { createContext, useCallback, useContext, useEffect, useMemo, useReducer, useRef, useState, type ReactNode } from 'react'
import { ApiError } from '../api/client'
import type { DecisionEntry } from '../api/clientApi'
import { useApi } from '../api/context'
import { decisionsQuery, meQuery, TEAM_KEY, TICKETS_KEY } from '../api/queries'
import { SignInExpiredError } from '../api/session'
import { answerKey } from '../api/teams'
import { completeOf } from '../reading/reading'
import { useRead } from '../reading/useRead'
import { afterFailure, classify, dueEntries, expired, isExpiredDecision, nextDueAt, priorityKey, sendAgain, takenMessage, ticketKey, type KeptMessage, type OutboxEntry } from './entry'
import { behaviorOf } from './kinds'
import { loadOutbox, OUTBOX_STORAGE_KEY, saveOutbox } from './storage'

/** How many decisions are on their way at once. */
const MOST_IN_FLIGHT = 3
/** While a decision is kept or queued at the node, the log is read this often, to see it end. */
const WATCH_MS = 3_000

export interface Outbox {
  /** Every decision kept until the node has it, oldest first. */
  entries: readonly OutboxEntry[]
  /** The requests decided and not yet done with, as the desk keys them: kept here, or queued at the node. They stay off the pile. */
  hiddenKeys: ReadonlySet<string>
  /** The messages the node has taken and whose conversation has not been read since: kept only in memory, so that a message stays where it was written until the node's own copy takes its place. */
  takenMessages: readonly KeptMessage[]
  /** Whether all sending waits for the person to sign in again. */
  isPaused: boolean
  enqueue: (entry: OutboxEntry) => void
  /** The conversation holds these messages now: they are shown from it, and not from here. */
  settle: (ids: readonly string[]) => void
  /** Sends a kept decision again, the same envelope, at once. */
  sendAgain: (id: string) => void
  /** Gives up a decision that has not been taken: the request comes back on the pile, and the desk is told so that it can give the draft back. */
  discard: (id: string) => void
  onDiscard: (listener: (entry: OutboxEntry) => void) => () => void
}

const NONE: Outbox = { entries: [], hiddenKeys: new Set(), takenMessages: [], isPaused: false, enqueue: () => undefined, settle: () => undefined, sendAgain: () => undefined, discard: () => undefined, onDiscard: () => () => undefined }

const OutboxContext = createContext<Outbox>(NONE)

/** The decisions in flight, and what is kept off the pile. Outside a provider there are none (a page that never decides). */
export const useOutbox = (): Outbox => useContext(OutboxContext)

/** What a decision of the log is about, as the desk keys it: what it answers of a request, or, for a priority, the ticket, or, for a new ticket, the decision itself (a key of its own, which no request has). */
const itemKeyOf = (entry: DecisionEntry): string =>
  entry.kind === 'prioritize' ? priorityKey(entry.org, entry.team, entry.target) : entry.kind === 'createTicket' ? ticketKey(entry.org, entry.team, entry.id) : answerKey(entry, { kind: entry.kind, target: entry.target })

const failureOf = (error: unknown): Parameters<typeof classify>[0] => {
  if (error instanceof SignInExpiredError) return { message: error.message, isSignIn: true }
  if (error instanceof ApiError) return { status: error.status, message: error.message, ...(error.code === undefined ? {} : { code: error.code }), ...(error.retryAfterSeconds === undefined ? {} : { retryAfterSeconds: error.retryAfterSeconds }) }
  return { message: error instanceof Error ? error.message : String(error), isNetwork: true }
}

/**
 * Keeps the decisions the owner made until the node has taken them, and sends them: one in flight at a time for each, three at once,
 * tried again after 5 seconds, 15 seconds, a minute, 5 minutes and every 5 minutes, or at once when the owner says so; stopped for a refusal
 * that will not change; paused while the sign-in is gone. They are kept in the browser (a reload resumes them) and never dropped before
 * the node says it took one: every 2xx is "taken". A request stays off the pile while its decision is kept here or queued at the node.
 */
export function OutboxProvider({ children, now = Date.now }: { children: ReactNode; now?: () => number }) {
  const api = useApi()
  const queryClient = useQueryClient()
  const [entries, setEntries] = useState<readonly OutboxEntry[]>(() => loadOutbox())
  const [isPaused, setIsPaused] = useState(false)
  /** The requests of decisions the node has taken, while what it says of them is being read. */
  const [settling, setSettling] = useState<ReadonlySet<string>>(() => new Set())
  /** The messages the node has taken, until the conversation that holds them has been read. */
  // stand-in-ok(device): the messages this device sent and the node took, drawn only until its own copy of each is read; no value of the node's
  const [takenMessages, setTakenMessages] = useState<readonly KeptMessage[]>([])
  // A counter that wakes the effect that starts what is due; never drawn.
  const [tick, wake] = useReducer((count: number) => count + 1, 1)
  const inFlight = useRef(new Set<string>())
  const listeners = useRef(new Set<(entry: OutboxEntry) => void>())
  // What is kept is written at the moment it changes, before the next render and before the desk moves on: a browser killed an instant after the
  // owner decided has the decision. The ref is the truth the changes are made on; the state is what is drawn.
  const entriesRef = useRef(entries)
  const commit = useCallback((next: readonly OutboxEntry[]) => {
    entriesRef.current = next
    saveOutbox(next)
    setEntries(next)
  }, [])
  // Another tab of the same browser keeps and ends decisions too: what it wrote is the truth.
  useEffect(() => {
    const onStorage = (event: StorageEvent): void => {
      if (event.key !== OUTBOX_STORAGE_KEY && event.key !== null) return
      entriesRef.current = loadOutbox()
      setEntries(entriesRef.current)
    }
    window.addEventListener('storage', onStorage)
    return () => window.removeEventListener('storage', onStorage)
  }, [])
  // The circumstance changed: the page was opened, or the sign-in is back after it was gone. What waits for its next try is tried now, not at the
  // time its backoff had set (which a reload or a new sign-in says nothing of): the owner is looking at it.
  const tryWaitingNow = useCallback(() => {
    if (entriesRef.current.some((entry) => entry.phase === 'retrying')) commit(entriesRef.current.map((entry) => (entry.phase === 'retrying' ? sendAgain(entry) : entry)))
  }, [commit])
  useEffect(() => tryWaitingNow(), [tryWaitingNow])
  const wasExpired = useRef(false)
  useEffect(
    () =>
      api.onSession((state) => {
        setIsPaused(state === 'expired')
        // `ok` is told after every call that works: only the first one after an expired sign-in is a change.
        if (state === 'ok' && wasExpired.current) tryWaitingNow()
        wasExpired.current = state === 'expired'
      }),
    [api, tryWaitingNow],
  )

  const update = useCallback(
    (id: string, change: (entry: OutboxEntry) => OutboxEntry | undefined) => {
      commit(
        entriesRef.current.flatMap((entry) => {
          if (entry.id !== id) return [entry]
          const changed = change(entry)
          return changed === undefined ? [] : [changed]
        }),
      )
    },
    [commit],
  )

  const attempt = useCallback(
    async (entry: OutboxEntry) => {
      inFlight.current.add(entry.id)
      try {
        // A decision signed longer ago than the protocol allows is not sent: the receiver would refuse it. It stops, and the person discards it and decides again.
        if (isExpiredDecision(entry, now())) {
          update(entry.id, expired)
          return
        }
        await behaviorOf(entry).send(api, entry)
        // The node has it: the entry is done at once. The request stays off the pile until what the node says of it has been read, so that it does
        // not come back for the moment between (a slow team node makes that moment long).
        update(entry.id, () => undefined)
        // A message does not leave the screen with the outbox: it stays, as written, until the conversation read after this holds it.
        if (entry.kind === 'message') setTakenMessages((taken) => [...taken.filter((one) => one.id !== entry.id), takenMessage(entry)])
        setSettling((keys) => new Set([...keys, entry.itemKey]))
        void Promise.all(behaviorOf(entry).invalidates().map((queryKey) => queryClient.invalidateQueries({ queryKey }))).finally(() => setSettling((keys) => new Set([...keys].filter((key) => key !== entry.itemKey))))
      } catch (error) {
        update(entry.id, (current) => afterFailure(current, classify(failureOf(error)), now()))
      } finally {
        inFlight.current.delete(entry.id)
        wake()
      }
    },
    [api, now, queryClient, update],
  )

  // Starts what is due, and wakes at the time the next waiting one is.
  useEffect(() => {
    if (isPaused) return undefined
    const room = MOST_IN_FLIGHT - inFlight.current.size
    for (const entry of dueEntries(entries, inFlight.current, now()).slice(0, Math.max(0, room))) void attempt(entry)
    const next = nextDueAt(entries)
    if (next === undefined) return undefined
    const timer = window.setTimeout(() => wake(), Math.max(0, next - now()))
    return () => window.clearTimeout(timer)
  }, [attempt, entries, isPaused, now, tick])

  const hasPending = entries.length > 0
  // The log is read where the viewer is known (a person on the claim page has no seat yet, and the node may refuse it).
  const me = useRead(meQuery(api))
  const log = completeOf(useRead({ ...decisionsQuery(api), enabled: me.status === 'complete', refetchInterval: hasPending ? WATCH_MS : decisionsQuery(api).refetchInterval }))
  const queuedKeys = useMemo(
    () => new Set((log?.entries ?? [] /* stand-in-ok(optional): before the log has been read nothing is known to be queued; the entries kept here hide their own requests */).flatMap((entry) => (entry.state.kind === 'queued' ? [itemKeyOf(entry)] : []))),
    [log],
  )
  const hiddenKeys = useMemo(() => new Set([...entries.map((entry) => entry.itemKey), ...settling, ...queuedKeys]), [entries, queuedKeys, settling])

  // A decision that was queued at the node and is not any more has ended: the team's view says what became of its request.
  const wasQueued = useRef<ReadonlySet<string>>(new Set())
  useEffect(() => {
    if ([...wasQueued.current].some((key) => !queuedKeys.has(key))) void Promise.all([queryClient.invalidateQueries({ queryKey: TEAM_KEY }), queryClient.invalidateQueries({ queryKey: TICKETS_KEY })])
    wasQueued.current = queuedKeys
  }, [queryClient, queuedKeys])

  const settle = useCallback((ids: readonly string[]) => {
    setTakenMessages((taken) => (taken.some((one) => ids.includes(one.id)) ? taken.filter((one) => !ids.includes(one.id)) : taken))
    // Stryker disable next-line ArrayDeclaration: a state setter is the same for the component's life, so a callback that depends on it is made once either way
  }, [])

  const value = useMemo<Outbox>(
    () => ({
      entries,
      hiddenKeys,
      takenMessages,
      isPaused,
      enqueue: (entry) => {
        if (!entriesRef.current.some((one) => one.id === entry.id)) commit([...entriesRef.current, entry])
      },
      settle,
      sendAgain: (id) => {
        update(id, sendAgain)
        wake()
      },
      discard: (id) => {
        const found = entriesRef.current.find((one) => one.id === id)
        update(id, () => undefined)
        if (found !== undefined) listeners.current.forEach((listener) => listener(found))
      },
      onDiscard: (listener) => {
        listeners.current.add(listener)
        return () => void listeners.current.delete(listener)
      },
    }),
    [commit, entries, hiddenKeys, isPaused, settle, takenMessages, update],
  )
  return <OutboxContext.Provider value={value}>{children}</OutboxContext.Provider>
}
