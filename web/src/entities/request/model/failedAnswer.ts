import type { KeptDecision, OutboxEntry } from '@/outbox/entry'

export type FailedAnswer = KeptDecision & { kind: 'answer'; phase: 'failed' }

/** A stopped answer still needs attention. Other stopped sends do not answer an inbox request. */
export const isFailedAnswer = (entry: OutboxEntry): entry is FailedAnswer => entry.kind === 'answer' && entry.phase === 'failed'

export const failedAnswerAnchor = (answer: FailedAnswer): string => `waiting-failure-${answer.id}`
