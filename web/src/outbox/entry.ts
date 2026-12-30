// A decision the owner made and the node has not yet taken: the signed envelope, kept until the node says it has it. It is made once,
// when the owner decides, and sent as many times as it takes: always the same envelope with the same id, which the node keeps once.
import type { Envelope, Message, Signed } from '../api/clientApi'
import { RETRIED_STATUSES } from '../api/errors'
import { isPastMaxAge } from './expiry'

/** Where a kept decision stands: on its way, waiting for the next try, or stopped for a reason that will not change by itself. */
export type Phase = 'sending' | 'retrying' | 'failed'

/** What was typed, kept so that discarding the decision gives it back to the desk: the words, the option, and the place of the request's page they are about. */
export interface DecisionDraft {
  text: string
  choice: string | null
  place?: { id: string; heading: string }
}

/** What a kept entry is. What differs between the kinds (how it is sent, what discarding gives back, the words of a refusal) is in `kinds.ts`, one place for each kind. */
export type EntryKind = 'answer' | 'priority' | 'ticket' | 'message'

export const ENTRY_KINDS: readonly EntryKind[] = ['answer', 'priority', 'ticket', 'message']

/** The kind of a decision kept without one: a `prioritize` envelope sets a ticket's priority, a `createTicket` makes a ticket, every other envelope answers a request. */
export const kindOfEnvelope = (envelope: Signed<Envelope>): 'answer' | 'priority' | 'ticket' => (envelope.body.kind === 'prioritize' ? 'priority' : envelope.body.kind === 'createTicket' ? 'ticket' : 'answer')

interface EntryBase {
  /** The signed document's id: the same for every try, and what the node knows it by. */
  id: string
  org: string
  team: string
  /** The request it answers, as the desk keys it (`org:team:request`), so that the request stays off the pile. */
  itemKey: string
  /** The request's title as the owner saw it, for the row of a decision that did not go. */
  itemTitle: string
  /** What was decided, for that row: the label of the option chosen and the words, as the owner gave them. */
  chosenLabel?: string
  text: string
  draft: DecisionDraft
  /** The notes the node keeps in its log with a decision's envelope. */
  title?: string
  choiceLabel?: string
  createdAt: string
  /** How many tries have ended without the node taking it. */
  attempts: number
  phase: Phase
  /** The next try, as a time, while `retrying`. */
  nextAt?: string
  /** Why the last try did not take, as the node (or the browser) said it. */
  reason?: string
  /** The HTTP status of the answer that stopped it or made it wait, when the node gave one: the words of some decisions, and what a screen says happened, are chosen by it. */
  status?: number
  /** The `code` of the node's 400 or 409 that stopped it (`ApiError.code`), as the node wrote it: what says the reason in our words when this client knows it. */
  code?: string
  /** It stopped because its signature is older than the protocol allows (`expiry.ts`): it was not sent, and the node gave no reason. */
  isExpired?: true
  /** A message the home node did not take in the hour after it was written: the tries stopped because the node did not answer, not because it refused. */
  isUnreachable?: true
}

/** A decision: an answer to a request, a ticket's priority, or a new ticket. */
export interface KeptDecision extends EntryBase {
  kind: 'answer' | 'priority' | 'ticket'
  envelope: Signed<Envelope>
}

/**
 * A message to an agent: the signed message, kept until the node has it, and what the conversation needs to say whose it is (the agent's `talkWith` and label as the
 * owner saw them) and to give the words back to its composer if it is discarded. It answers no request, so it keeps nothing off the desk: its `itemKey` is its own.
 */
export interface KeptMessage extends EntryBase {
  kind: 'message'
  signed: Signed<Message>
  talkWith: string
  agentLabel: string
}

export type OutboxEntry = KeptDecision | KeptMessage

/** The anchor of a kept message in its conversation (`#sent-<id>`), which a link to a message that did not go opens the conversation at. */
export const MESSAGE_ANCHOR = 'sent-'

/** The key of a message entry: what it is filed under, which no request has. */
export const messageKey = (org: string, team: string, id: string): string => `message:${org}:${team}:${id}`

/** Whether the entry is a message to the conversation of `talkWith` in the team: the conversation shows it until the node has taken it. */
export const isMessageIn = (entry: OutboxEntry, org: string, team: string, talkWith: string): entry is KeptMessage =>
  entry.kind === 'message' && entry.org === org && entry.team === team && entry.talkWith === talkWith

/** The key of a decision that sets a ticket's priority: `itemKey` of its entry, and what the log's entry of it is matched by. A request's key never starts with `priority:`. */
export const priorityKey = (org: string, team: string, target: string): string => `priority:${org}:${team}:${target}`

/** The key of a decision that makes a ticket: `itemKey` of its entry, and what the log's entry of it is matched by (the envelope's id, since no ticket exists yet to name). A request's key never starts with `ticket:`. */
export const ticketKey = (org: string, team: string, id: string): string => `ticket:${org}:${team}:${id}`

/** The wait before try number `attempts` + 1, in milliseconds: 5 seconds, 15 seconds, a minute, 5 minutes, and 5 minutes after that. */
export const BACKOFF_MS: readonly number[] = [5_000, 15_000, 60_000, 300_000]

export const backoffMs = (attempts: number): number => BACKOFF_MS[Math.min(Math.max(attempts, 1), BACKOFF_MS.length) - 1] ?? 300_000

/** How a try that did not take ends: it is tried again, it stops for good, or all sending waits for the sign-in. */
export type Failure = { kind: 'retry'; reason: string; retryAfterMs?: number; status?: number; code?: string } | { kind: 'stop'; reason: string; status?: number; code?: string } | { kind: 'sign-in' }

export function classify(failure: { status?: number; code?: string; message: string; isNetwork?: boolean; isSignIn?: boolean; retryAfterSeconds?: number }): Failure {
  if (failure.isSignIn === true) return { kind: 'sign-in' }
  if (failure.isNetwork === true) return { kind: 'retry', reason: failure.message }
  const status = failure.status
  if (status !== undefined && (status >= 500 || RETRIED_STATUSES.includes(status))) {
    const retryAfterMs = failure.retryAfterSeconds === undefined ? undefined : Math.min(failure.retryAfterSeconds, 3600) * 1000
    return { kind: 'retry', reason: failure.message, status, ...(failure.code === undefined ? {} : { code: failure.code }), ...(retryAfterMs === undefined ? {} : { retryAfterMs }) }
  }
  return { kind: 'stop', reason: failure.message, ...(status === undefined ? {} : { status }), ...(failure.code === undefined ? {} : { code: failure.code }) }
}

/** How long a message is tried for: the hour after which an agent that is away lets it expire. A home node that has not taken it by then has not been reached. */
export const MESSAGE_TRIED_FOR_MS = 60 * 60 * 1000

export const isExpiredMessage = (entry: OutboxEntry, now: number): boolean =>
  entry.kind === 'message' && now - Date.parse(entry.signed.body.at) >= MESSAGE_TRIED_FOR_MS

export const messageWindowEnded = (entry: OutboxEntry): OutboxEntry => ({ ...withoutNext(entry), phase: 'failed', isUnreachable: true })

/** The entry after a try that ended: waiting for the next, or stopped. A refusal that will not change gives `failed`: a decision is then only discarded (sent again as it is, it would be refused again), a message can still be sent again. */
export function afterFailure(entry: OutboxEntry, failure: Failure, now: number): OutboxEntry {
  if (failure.kind === 'sign-in') return { ...entry, phase: 'sending' }
  const attempts = entry.attempts + 1
  // A message can no longer go once the one-hour window has ended. The composer can take its words for a new message.
  if (failure.kind === 'retry' && entry.kind === 'message' && now - Date.parse(entry.createdAt) >= MESSAGE_TRIED_FOR_MS) {
    return messageWindowEnded({ ...entry, attempts, reason: failure.reason })
  }
  if (failure.kind === 'stop') return { ...withoutNext(entry), attempts, phase: 'failed', reason: failure.reason, ...(failure.status === undefined ? {} : { status: failure.status }), ...(failure.code === undefined ? {} : { code: failure.code }) }
  const wait = failure.retryAfterMs === undefined ? backoffMs(attempts) : Math.max(failure.retryAfterMs, backoffMs(attempts))
  return { ...withoutNext(entry), attempts, phase: 'retrying', nextAt: new Date(now + wait).toISOString(), reason: failure.reason, ...(failure.status === undefined ? {} : { status: failure.status }), ...(failure.code === undefined ? {} : { code: failure.code }) }
}

/** The entry without what a try that ended left: its next time, and the status and the code that stopped it. */
const withoutNext = ({ nextAt: _nextAt, status: _status, code: _code, isUnreachable: _isUnreachable, ...rest }: OutboxEntry): OutboxEntry => rest

/** Whether a decision (never a message, which has its own hour) is too old to be sent: the receiver would refuse it. */
export const isExpiredDecision = (entry: OutboxEntry, nowMs: number): boolean => entry.kind !== 'message' && isPastMaxAge(entry.envelope.body.at, nowMs)

/** The entry stopped for its age: failed, with nothing to wait for and no reason, since no node refused it. */
export const expired = ({ reason: _reason, ...rest }: OutboxEntry): OutboxEntry => ({ ...withoutNext(rest as OutboxEntry), phase: 'failed', isExpired: true })

/**
 * A message the node has taken, as its conversation shows it until the node's own copy is read: still on its way as far as the page can tell, with nothing left of
 * the tries that came before.
 */
export const takenMessage = ({ nextAt: _nextAt, status: _status, code: _code, reason: _reason, isUnreachable: _isUnreachable, ...rest }: KeptMessage): KeptMessage => ({ ...rest, phase: 'sending' })

/**
 * "Send again": the same envelope, at once, whatever the wait was. No screen offers it for an answer that stopped: on its way again, that answer would stand
 * ahead of a later one already under way (spec/answer-order).
 */
export const sendAgain = (entry: OutboxEntry): OutboxEntry => ({ ...withoutNext(entry), phase: 'sending' })

/** A waiting entry is due at its time, and at once when its time is missing or is not one: it is never left waiting for nothing. */
const isDue = (entry: OutboxEntry, now: number): boolean => {
  const at = entry.nextAt === undefined ? Number.NaN : Date.parse(entry.nextAt)
  return Number.isNaN(at) || at <= now
}

/**
 * Whether an answer waits for one kept before it on the same request, so that the node gets a comment and the decision after it in the order they were written
 * (spec/answer-order). One that stopped holds nothing: it is not sent again as it is.
 */
const isHeld = (entry: OutboxEntry, index: number, entries: readonly OutboxEntry[]): boolean =>
  entry.kind === 'answer' && entries.slice(0, index).some((earlier) => earlier.kind === 'answer' && earlier.itemKey === entry.itemKey && earlier.phase !== 'failed')

/** The entries that wait for nothing kept before them: the only ones that are sent, or that a timer is set for. */
const unheld = (entries: readonly OutboxEntry[]): OutboxEntry[] => entries.filter((entry, index) => !isHeld(entry, index, entries))

/** The entries that should be tried now: on their way and not in flight, or waiting and their time has come; never a held one. */
export function dueEntries(entries: readonly OutboxEntry[], inFlight: ReadonlySet<string>, now: number): OutboxEntry[] {
  return unheld(entries).filter((entry) => !inFlight.has(entry.id) && (entry.phase === 'sending' || (entry.phase === 'retrying' && isDue(entry, now))))
}

/** When the earliest waiting entry is due, for the timer; nothing when none waits. */
export function nextDueAt(entries: readonly OutboxEntry[]): number | undefined {
  const times = unheld(entries).flatMap((entry) => (entry.phase === 'retrying' && entry.nextAt !== undefined && !Number.isNaN(Date.parse(entry.nextAt)) ? [Date.parse(entry.nextAt)] : []))
  return times.length === 0 ? undefined : Math.min(...times)
}
