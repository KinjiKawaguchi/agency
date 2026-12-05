// The decision log (`GET /api/decisions`): what was decided, by whom, and how far each decision got. It is read once, here, before the desk draws its recent decisions.
import type { DecisionLog } from './clientApi'
import { count, list, maybe, obj, reading, tagged, text, word } from './shape'

const entry = obj<DecisionLog['entries'][number]>({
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
  state: tagged('kind', { queued: obj({ attempts: count, nextAt: text, lastError: maybe(text) }), refused: obj({ message: text }) }),
})

export const readDecisionLog = reading(obj<DecisionLog>({ entries: list(entry) }), 'decision log')
