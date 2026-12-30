/**
 * What the team's node refused a message for, from the words the home node repeats (crates/agency-core/src/conversations/refusal.rs, `in_own_words`): a closed list, so a
 * refusal has a kind, and anything that is not on the list is the team node's own, with no reason given. A message the node holds as expired has no refusal word and is `expired`.
 */
export type Refusal =
  | { kind: 'agentGone' | 'custody' | 'expired' | 'takesNone' | 'ownerOnly' | 'noAgent' | 'runtime' | 'node' }
  | { kind: 'runtime'; reason: RuntimeReason }

/** The reasons a runtime gives that have no line of their own: custody, owner and expired are said as the kinds they are. */
export type RuntimeReason = 'signature' | 'device' | 'definition' | 'malformed'

const WHOLE: Readonly<Record<string, Refusal>> = {
  'the message expired, or its time is too far ahead': { kind: 'expired' },
  'this team takes no messages now': { kind: 'takesNone' },
  'this device cannot write to agents: its key is not kept as this team takes': { kind: 'custody' },
  'only the owner of this team writes to its agents': { kind: 'ownerOnly' },
  'no agent of this team takes messages at that target': { kind: 'noAgent' },
  "the team's runtime refused the message": { kind: 'runtime' },
}

const RUNTIME_PREFIX = "the team's runtime refused the message: "

const RUNTIME_REASONS: Readonly<Record<string, Refusal>> = {
  custody: { kind: 'custody' },
  owner: { kind: 'ownerOnly' },
  expired: { kind: 'expired' },
  signature: { kind: 'runtime', reason: 'signature' },
  device: { kind: 'runtime', reason: 'device' },
  definition: { kind: 'runtime', reason: 'definition' },
  malformed: { kind: 'runtime', reason: 'malformed' },
}

/** Whether `said` is a key of `table` as its own entry (a word such as `constructor` is not one). */
const own = (table: Readonly<Record<string, Refusal>>, said: string): Refusal | undefined => (Object.hasOwn(table, said) ? table[said] : undefined)

/** The refusal a message was held for; `said` is what the node repeated, if it said anything. */
export function refusalOf(said: string | undefined): Refusal {
  if (said === undefined) return { kind: 'node' }
  const whole = own(WHOLE, said)
  if (whole !== undefined) return whole
  if (said.startsWith(RUNTIME_PREFIX)) return own(RUNTIME_REASONS, said.slice(RUNTIME_PREFIX.length)) ?? { kind: 'node' }
  return { kind: 'node' }
}
