import type { DecisionEntry } from '../api/clientApi'
import type { Move } from '../api/moves'
import { answerKey, wordsKey } from '../api/teams'
import { priorityKey, ticketKey, type OutboxEntry } from './entry'

/*
 * What is taken off the pile while a decision is on its way. A comment decides nothing: words with no option picked, sent as an `answer`, are keyed apart
 * (`wordsKey`), so that they leave a request with options where it is. A judgement in words is a judgement, as the node has it.
 */

/** What an entry of the node's log is about, as the desk keys it: what it answers of a request, or, for a priority, the ticket, or, for a new ticket, the decision itself (a key of its own, which no request has). */
export const loggedKey = (entry: DecisionEntry): string => {
  if (entry.kind === 'prioritize') return priorityKey(entry.org, entry.team, entry.target)
  if (entry.kind === 'createTicket') return ticketKey(entry.org, entry.team, entry.id)
  const answered = answerKey(entry, { kind: entry.kind, target: entry.target })
  return entry.kind === 'answer' && entry.choice === undefined ? wordsKey(answered) : answered
}

/** What an entry the browser keeps is about: its item. */
export const keptKey = (entry: OutboxEntry): string => {
  // An entry is read back from the browser's storage, which checks no payload.
  const payload = entry.kind === 'answer' && entry.envelope.body.kind === 'answer' ? entry.envelope.body.payload : undefined
  return payload !== undefined && payload.choice === undefined ? wordsKey(entry.itemKey) : entry.itemKey
}

/**
 * Where a comment puts its request: in talk, with no reply to it yet, whatever group it was in, and no longer put off. It is what the node answers once it has the comment (`talk_of` in
 * `request_talk.rs`, which looks for a reply only after the member's newest message, and `answered` in `holds.rs`, which ends the hold), docs/protocol.md, "Requests in talk".
 */
export const moveOfComment = (key: string, takenAt?: number): Move => ({ key, into: { inTalk: { isUnread: false } }, takenAt })
