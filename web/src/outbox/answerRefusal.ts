import type { DecisionEntry } from '@/api/clientApi'
import type { OutboxEntry } from './entry'

const WORDS_REFUSED = 'this device cannot write to agents: its key is not kept as this team takes'
const TEAM_REFUSED = "the team's node refused: "

export type AnswerRecovery = 'choiceOnly' | 'readCurrent' | 'again'

function recoveryOf(message: string | undefined, target: string, account: string, text: string, choice: string | undefined): AnswerRecovery | undefined {
  if (message === WORDS_REFUSED && text.trim() !== '' && choice !== undefined) return 'choiceOnly'
  if (message === `no request ${target} waits for a decision from ${account}`) return 'readCurrent'
}

export function canGiveBackChoiceOnly(entry: OutboxEntry): boolean {
  return keptAnswerRecovery(entry) === 'choiceOnly'
}

export function keptAnswerRecovery(entry: OutboxEntry): AnswerRecovery | undefined {
  if (entry.kind !== 'answer' || entry.phase !== 'failed') return undefined
  const { target, account } = entry.envelope.body
  const message = entry.status === 409 && entry.reason?.startsWith(TEAM_REFUSED) ? entry.reason.slice(TEAM_REFUSED.length) : entry.status === 403 ? entry.reason : undefined
  return recoveryOf(message, target, account, entry.text, entry.draft.choice ?? undefined)
}

export function loggedAnswerRecovery(entry: DecisionEntry, account: string): AnswerRecovery | undefined {
  if ((entry.kind !== 'answer' && entry.kind !== 'judge') || entry.state.kind !== 'refused') return undefined
  return recoveryOf(entry.state.message, entry.target, account, entry.text, entry.choice) ?? 'again'
}
