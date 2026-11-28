// What differs between the kinds of kept entry, in one place: a new kind is one more row here and not another test in each file that draws or sends entries.
import type { ApiClient } from '../api/client'
import type { EntryKind, OutboxEntry } from './entry'
import { refusalOf, type Refusal } from './priorityRefusal'

export interface KindBehavior {
  /** Sends the kept document to the node. A 2xx is "the node has it". */
  send: (api: ApiClient, entry: OutboxEntry) => Promise<unknown>
  /** Whether discarding the entry gives what was typed back to the desk's draft of the request it answers. */
  givesDraftBack: boolean
  /** The refusal of the node that the page has words for, when it has any. */
  refusalOf: (status: number | undefined, reason: string | undefined) => Refusal | undefined
}

const sendEnvelope = (api: ApiClient, entry: OutboxEntry): Promise<unknown> =>
  api.decideSigned(entry.org, entry.team, { envelope: entry.envelope, ...(entry.title === undefined ? {} : { title: entry.title }), ...(entry.choiceLabel === undefined ? {} : { choiceLabel: entry.choiceLabel }) })

export const KIND_BEHAVIORS: Readonly<Record<EntryKind, KindBehavior>> = {
  answer: { send: sendEnvelope, givesDraftBack: true, refusalOf: () => undefined },
  // A priority answers no request, so there is no draft of the desk to give back; the refusals of the owner-only route have words of their own.
  priority: { send: sendEnvelope, givesDraftBack: false, refusalOf },
}

export const behaviorOf = (entry: OutboxEntry): KindBehavior => KIND_BEHAVIORS[entry.kind]
