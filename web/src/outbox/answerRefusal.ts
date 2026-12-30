import type { OutboxEntry } from './entry'

/** The same refusal as the one the team's node gives to a message whose key custody is not accepted. */
const WORDS_REFUSED = 'this device cannot write to agents: its key is not kept as this team takes'

export function canGiveBackChoiceOnly(entry: OutboxEntry): boolean {
  return entry.kind === 'answer' && entry.phase === 'failed' && entry.status === 403 && entry.reason === WORDS_REFUSED && entry.text !== '' && entry.draft.choice !== null
}

/** The team does not say whether the request ended or whether it now waits for another member. */
export function noLongerWaitsForAnswer(entry: OutboxEntry): boolean {
  if (entry.kind !== 'answer' || entry.phase !== 'failed' || entry.status !== 403) return false
  const { target, account } = entry.envelope.body
  return entry.reason === `no request ${target} waits for a decision from ${account}`
}
