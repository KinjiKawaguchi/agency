import { useQueryClient } from '@tanstack/react-query'
import { createContext, useCallback, useContext, useEffect, useLayoutEffect, useMemo, useReducer, useRef, useState, type ReactNode } from 'react'
import { ApiError } from '@/api/client'
import type { DecisionEntry } from '@/api/clientApi'
import { useApi } from '@/api/context'
import { nextMoment, type Move } from '@/api/moves'
import { decisionsQuery, meQuery, TEAM_KEY, TICKETS_KEY } from '@/api/queries'
import { SignInExpiredError } from '@/api/session'
import { completeOf, useRead } from '@/shared/reading'
import { afterFailure, classify, dueEntries, expired, isExpiredDecision, isExpiredMessage, messageWindowEnded, nextDueAt, sendAgain, takenMessage, type KeptMessage, type OutboxEntry } from './entry'
import { keptKey, loggedKey } from './hiddenKeys'
import { behaviorOf } from './kinds'
import { canGiveBackChoiceOnly, loggedAnswerRecovery } from './answerRefusal'
import { useOutboxStore } from './useOutboxStore'

/** How many decisions are on their way at once. */
const MOST_IN_FLIGHT = 3
/** While a decision is kept or queued at the node, the log is read this often, to see it end. */
const WATCH_MS = 3_000

export interface Outbox {
  /** Whether what is kept here is known for this account. A page can learn who the viewer is before the outbox does; until both know, no request may be taken for one without a kept answer. */
  isReadFor: (account: string) => boolean
  /** Every decision kept until the node has it, oldest first. */
  entries: readonly OutboxEntry[]
  /** Entries the node reports for the current account. */
  decisions: readonly DecisionEntry[]
  /** The requests decided and not yet done with, as the desk keys them: kept here, or queued at the node. They stay off the pile. */
  hiddenKeys: ReadonlySet<string>
  /** Where the viewer has just moved requests to (put off, taken back, commented on), in the order they did it, a comment that is still on its way last: laid over every reading of the teams that may not have it (`withMoves`). */
  moves: readonly Move[]
  /** Moves a request at once, and says of the same move, by its id, when the node took it: it survives the button that was pressed, which leaves with its row. */
  place: (id: string, move: Move) => void
  /** The messages the node has taken and whose conversation has not been read since: kept only in memory, so that a message stays where it was written until the node's own copy takes its place. */
  takenMessages: readonly KeptMessage[]
  /** Whether all sending waits for the person to sign in again. */
  isPaused: boolean
  enqueue: (entry: OutboxEntry) => void
  /** The conversation holds these messages now: they are shown from it, and not from here. */
  settle: (ids: readonly string[]) => void
  /** Sends a kept decision again, the same envelope, at once. */
  sendAgain: (id: string) => void
  /** Gives up a decision that stopped: the request comes back on the pile, and the desk is told so that it can give the draft back. */
  discard: (id: string, choiceOnly?: boolean) => void
  onDiscard: (listener: (entry: OutboxEntry) => void) => () => void
}

const NONE: Outbox = { isReadFor: () => true, entries: [], decisions: [], hiddenKeys: new Set(), moves: [], place: () => undefined, takenMessages: [], isPaused: false, enqueue: () => undefined, settle: () => undefined, sendAgain: () => undefined, discard: () => undefined, onDiscard: () => () => undefined }

const OutboxContext = createContext<Outbox>(NONE)

/** The decisions in flight, and what is kept off the pile. Outside a provider there are none (a page that never decides). */
export const useOutbox = (): Outbox => useContext(OutboxContext)

const accountOf = (entry: OutboxEntry): string => entry.kind === 'message' ? entry.signed.body.account : entry.envelope.body.account

const failureOf = (error: unknown): Parameters<typeof classify>[0] => {
  if (error instanceof SignInExpiredError) return { message: error.message, isSignIn: true }
  if (error instanceof ApiError) return { status: error.status, message: error.message, ...(error.code === undefined ? {} : { code: error.code }), ...(error.retryAfterSeconds === undefined ? {} : { retryAfterSeconds: error.retryAfterSeconds }) }
  return { message: error instanceof Error ? error.message : String(error), isNetwork: true }
}

/**
 * Keeps the decisions the owner made until the node has taken them, and sends them: one in flight at a time for each, three at once,
 * tried again after 5 seconds, 15 seconds, a minute, 5 minutes and every 5 minutes, or at once when the owner says so; an answer waits for the one kept before it on the same request; stopped for a refusal
 * that will not change; paused while the sign-in is gone. They are kept in the browser (a reload resumes them) and never dropped before
 * the node says it took one: every 2xx is "taken". A request stays off the pile while its decision is kept here or queued at the node.
 */
export function OutboxProvider({ children, now = Date.now }: { children: ReactNode; now?: () => number }) {
  const api = useApi()
  const queryClient = useQueryClient()
  const me = completeOf(useRead(meQuery(api)))
  const account = me?.account.id
  const activeAccount = useCallback(() => queryClient.getQueryData(meQuery(api).queryKey)?.account.id, [api, queryClient])
  const [isPaused, setIsPaused] = useState(false)
  /** What the viewer moved, and the decisions and comments the node has taken, each without a `takenAt` while what it says of them is being read; of an account where it was sent for one. */
  const [placed, setPlaced] = useState<ReadonlyMap<string, Move & { account?: string }>>(() => new Map())
  const place = useCallback((id: string, move: Move) => setPlaced((now) => new Map([...now, [id, move]])), [])
  /** The messages the node has taken, until the conversation that holds them has been read. */
  // stand-in-ok(device): the messages this device sent and the node took, drawn only until its own copy of each is read; no value of the node's
  const [takenMessages, setTakenMessages] = useState<readonly KeptMessage[]>([])
  // A counter that wakes the effect that starts what is due; never drawn.
  const [tick, wake] = useReducer((count: number) => count + 1, 1)
  const inFlight = useRef(new Set<string>())
  const listeners = useRef(new Set<(entry: OutboxEntry) => void>())
  const tellDiscard = useCallback((entry: OutboxEntry) => {
    if (activeAccount() === accountOf(entry)) listeners.current.forEach((listener) => listener(entry))
  }, [activeAccount])
  const { entries: kept, commit } = useOutboxStore(tellDiscard)
  const entries = useMemo(() => account === undefined ? NONE.entries : kept.filter((entry) => accountOf(entry) === account), [account, kept])
  // The circumstance changed: the page was opened, or the sign-in is back after it was gone. What waits for its next try is tried now, not at the
  // time its backoff had set (which a reload or a new sign-in says nothing of): the owner is looking at it.
  const tryWaitingNow = useCallback((id: string) => {
    commit((stored) => {
      const waits = (entry: OutboxEntry): boolean => accountOf(entry) === id && entry.phase === 'retrying'
      return stored.some(waits) ? stored.map((entry) => waits(entry) ? sendAgain(entry) : entry) : stored
    })
  }, [commit])
  useEffect(() => { if (account !== undefined) tryWaitingNow(account) }, [account, tryWaitingNow])
  const wasExpired = useRef(false)
  useEffect(
    () =>
      api.onSession((state) => {
        if (state === 'expired') {
          wasExpired.current = true
          setIsPaused(true)
        } else if (wasExpired.current) {
          wasExpired.current = false
          // The next sign-in may be a different account. Verify it before any kept write resumes.
          void queryClient.fetchQuery({ ...meQuery(api), staleTime: 0 }).then((fresh) => {
            if (wasExpired.current) return
            tryWaitingNow(fresh.account.id)
            setIsPaused(false)
          }, () => { wasExpired.current = true })
        }
      }),
    [api, queryClient, tryWaitingNow],
  )

  const update = useCallback(
    (id: string, change: (entry: OutboxEntry) => OutboxEntry | undefined) => {
      commit((stored) => {
        const entry = stored.find((one) => one.id === id)
        if (entry === undefined) return stored
        const changed = change(entry)
        if (changed === entry) return stored
        return changed === undefined ? stored.filter((one) => one.id !== id) : stored.map((one) => one.id === id ? changed : one)
      })
    },
    [commit],
  )

  const attempt = useCallback(
    async (entry: OutboxEntry) => {
      if (activeAccount() !== accountOf(entry)) return
      inFlight.current.add(entry.id)
      try {
        if (isExpiredMessage(entry, now())) {
          update(entry.id, messageWindowEnded)
          return
        }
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
        const settling = { account: accountOf(entry), key: keptKey(entry) }
        const takenAt = nextMoment()
        place(entry.id, settling)
        void Promise.all(behaviorOf(entry).invalidates().map((queryKey) => queryClient.invalidateQueries({ queryKey }))).finally(() => {
          // From here on the readings say where the request of a comment is, those that began after the node took it. (While the log is read the node may still have it queued for another node.)
          place(entry.id, { ...settling, takenAt })
        })
      } catch (error) {
        update(entry.id, (current) => current.phase === 'failed' ? current : afterFailure(current, classify(failureOf(error)), now()))
      } finally {
        inFlight.current.delete(entry.id)
        wake()
      }
    },
    [activeAccount, api, now, place, queryClient, update],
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
  const log = completeOf(useRead({ ...decisionsQuery(api), enabled: account !== undefined, refetchInterval: hasPending ? WATCH_MS : decisionsQuery(api).refetchInterval }))
  const decisions = account === undefined ? NONE.decisions : log?.entries ?? NONE.decisions
  const queuedKeys = useMemo(
    () => new Set(decisions.flatMap((entry) => entry.state.kind === 'queued' ? [loggedKey(entry)] : [])),
    [decisions],
  )
  // An entry that stopped moves nothing: it is kept until the person gives it up.
  const moves = useMemo<readonly Move[]>(
    () => [...[...placed.values()].filter((one) => (one.account ?? account) === account), ...[...entries.filter((entry) => entry.phase !== 'failed').map(keptKey), ...queuedKeys].map((key) => ({ key }))],
    [account, entries, placed, queuedKeys],
  )
  // A decision hides its request while it is under way, and until what the node says of it has been read. (No request is hidden under the key of a hold.)
  const hiddenKeys = useMemo(() => new Set([...entries.map(keptKey), ...moves.filter((one) => one.takenAt === undefined).map((one) => one.key)]), [entries, moves])

  // A decision that was queued at the node and is not any more has ended: the team's view says what became of its request, once it is read after this moment. Before the page is drawn, so
  // that the request of a comment is not seen anywhere else in between.
  const wasQueued = useRef<ReadonlySet<string>>(new Set())
  useLayoutEffect(() => {
    const ended = [...wasQueued.current].filter((key) => !queuedKeys.has(key))
    wasQueued.current = queuedKeys
    for (const key of ended) place(key, { key, takenAt: nextMoment() })
    if (ended.length > 0) void Promise.all([queryClient.invalidateQueries({ queryKey: TEAM_KEY }), queryClient.invalidateQueries({ queryKey: TICKETS_KEY })])
  }, [place, queryClient, queuedKeys])

  const settle = useCallback((ids: readonly string[]) => {
    setTakenMessages((taken) => (taken.some((one) => ids.includes(one.id)) ? taken.filter((one) => !ids.includes(one.id)) : taken))
    // Stryker disable next-line ArrayDeclaration: a state setter is the same for the component's life, so a callback that depends on it is made once either way
  }, [])

  const value = useMemo<Outbox>(
    () => ({
      isReadFor: (id) => id === account,
      entries,
      decisions,
      hiddenKeys,
      moves,
      place,
      takenMessages: takenMessages.filter((entry) => account !== undefined && accountOf(entry) === account),
      isPaused,
      enqueue: (entry) => {
        commit((stored) => stored.some((one) => one.id === entry.id) ? stored : [...stored, entry])
      },
      settle,
      sendAgain: (id) => {
        update(id, (entry) => {
          if (activeAccount() !== accountOf(entry) || entry.isUnreachable === true) return entry
          if (isExpiredMessage(entry, now())) return messageWindowEnded(entry)
          // A stopped answer no longer holds the next one open. A stale Retry must not take its place back.
          return entry.kind === 'answer' && entry.phase !== 'retrying' ? entry : sendAgain(entry)
        })
        wake()
      },
      discard: (id, choiceOnly = false) => {
        // Only one that stopped is given up: one under way may still reach the node, and letting it go would send the answer behind it beside it.
        let removed: OutboxEntry | undefined
        update(id, (entry) => {
          const idOfAccount = activeAccount()
          if (idOfAccount === undefined || accountOf(entry) !== idOfAccount) return entry
          const logged = decisions.find((one) => one.id === entry.id)
          const recovery = logged === undefined ? undefined : loggedAnswerRecovery(logged, idOfAccount)
          if (entry.phase !== 'failed' && recovery === undefined) return entry
          if (choiceOnly && !canGiveBackChoiceOnly(entry) && recovery !== 'choiceOnly') return entry
          removed = choiceOnly ? { ...entry, draft: { text: '', choice: entry.draft.choice } } : entry
          return undefined
        })
        if (removed !== undefined) tellDiscard(removed)
      },
      onDiscard: (listener) => {
        listeners.current.add(listener)
        return () => void listeners.current.delete(listener)
      },
    }),
    [account, activeAccount, commit, decisions, entries, hiddenKeys, isPaused, moves, now, place, settle, takenMessages, tellDiscard, update],
  )
  return <OutboxContext.Provider value={value}>{children}</OutboxContext.Provider>
}
