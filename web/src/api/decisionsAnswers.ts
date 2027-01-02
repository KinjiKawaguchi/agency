// The decision log (`GET /api/decisions`): what was decided, by whom, and how far each decision got. It is read once, here, before the desk draws its recent decisions.
// One decision (`GET /api/decisions/<id>`) is the same, with the request it answered as the node read it then.
import type { DecisionEntry, DecisionLog } from './clientApi'
import { count, list, maybe, obj, partOf, reading, tagged, text, word, type Fields } from './shape'
import { request } from './teamSnapshotAnswers'

/** What the log gives of a decision: everything but the request, which only one decision read alone carries. */
type Logged = Exclude<keyof DecisionEntry, 'request'>

const fields: Fields<Pick<DecisionEntry, Logged>> = {
  id: text,
  org: text,
  team: text,
  kind: word(),
  target: text,
  title: maybe(text),
  text,
  choice: maybe(text),
  choiceLabel: maybe(text),
  relayedFor: maybe(obj({ id: text, label: text })),
  signer: maybe(text),
  decidedAt: text,
  state: tagged('kind', { queued: obj({ attempts: count, nextAt: text, lastError: maybe(text) }), refused: obj({ message: text, code: maybe(text) }) }),
}

const entry = partOf<DecisionEntry, Logged>(fields)

export const readDecisionLog = reading(obj<DecisionLog>({ entries: list(entry) }), 'decision log')

export const readDecisionEntry = reading(obj<DecisionEntry>({ ...fields, request: maybe(request) }), 'decision')
