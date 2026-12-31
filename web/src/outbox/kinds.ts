// What differs between the kinds of kept entry, in one place: a new kind is one more row here and not another test in each file that draws or sends entries.
import type { ApiClient } from '../api/client'
import { CONVERSATIONS_KEY, DECISIONS_KEY, TEAM_KEY, TICKETS_KEY } from '../api/queries'
import type { EntryKind, KeptDecision, KeptMessage, OutboxEntry } from './entry'
import { refusalOf, type Refusal } from './priorityRefusal'
import { ticketRefusalOf } from './ticketRefusal'

/** Where discarding a failed entry gives what was typed back to: the desk's draft of the request, or nowhere. */
export type DraftReturn = 'desk' | 'none'

export interface KindBehavior<Entry extends OutboxEntry = OutboxEntry> {
  /** Sends the kept document to the node. A 2xx is "the node has it". */
  send: (api: ApiClient, entry: Entry) => Promise<unknown>
  draftReturnsTo: DraftReturn
  /** The refusal of the node that the page has words for, when it has any. */
  refusalOf: (status: number | undefined, reason: string | undefined, code?: string) => Refusal | undefined
  /** What is read again once the node has taken one, so that what it says of it is on the screen. Asked when it is needed, not when the table is made. */
  invalidates: () => ReadonlyArray<readonly string[]>
}

const sendEnvelope = (api: ApiClient, entry: KeptDecision): Promise<unknown> =>
  api.decideSigned(entry.org, entry.team, { envelope: entry.envelope, ...(entry.title === undefined ? {} : { title: entry.title }), ...(entry.choiceLabel === undefined ? {} : { choiceLabel: entry.choiceLabel }) })

const sendMessage = (api: ApiClient, entry: KeptMessage): Promise<unknown> => api.sendMessage(entry.org, entry.team, { message: entry.signed })

const decisionReads = (): ReadonlyArray<readonly string[]> => [DECISIONS_KEY, TEAM_KEY, TICKETS_KEY]

type Behaviors = { readonly [Kind in EntryKind]: KindBehavior<Extract<OutboxEntry, { kind: Kind }>> }

export const KIND_BEHAVIORS: Behaviors = {
  answer: { send: sendEnvelope, draftReturnsTo: 'desk', refusalOf: () => undefined, invalidates: decisionReads },
  // A priority answers no request, so there is no draft of the desk to give back; the refusals of the owner-only route have words of their own.
  priority: { send: sendEnvelope, draftReturnsTo: 'none', refusalOf, invalidates: decisionReads },
  // A new ticket answers no request either, so nothing of the desk is given back (the dialog that made it keeps what was typed until the node takes it); the refusals of the owner-only kind have words of their own.
  ticket: { send: sendEnvelope, draftReturnsTo: 'none', refusalOf: ticketRefusalOf, invalidates: decisionReads },
  // A message answers no request and is no decision: what the node says of it is in its conversation. Discarding one drops it; "Write again" is what gives its words back.
  message: { send: sendMessage, draftReturnsTo: 'none', refusalOf: () => undefined, invalidates: () => [CONVERSATIONS_KEY] },
}

/** The behavior of an entry's kind. One row serves the entries of its kind only, which is what the table's type says; the union is asked once, here. */
export const behaviorOf = (entry: OutboxEntry): KindBehavior => KIND_BEHAVIORS[entry.kind] as KindBehavior
