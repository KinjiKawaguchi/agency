import type { DecisionEntry } from '../api/clientApi'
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
