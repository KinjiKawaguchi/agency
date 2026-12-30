import '@/i18n/areas/inboxPage'
import '@/i18n/areas/requestParts'
import type { ReactNode } from 'react'
import type { DecisionEntry, Me } from '@/api/clientApi'
import { requestKey } from '@/api/teams'
import { writeTail } from '@/api/writeFailure'
import type { Draft } from '@/entities/draft'
import { useI18n } from '@/i18n'
import { loggedAnswerRecovery } from '@/outbox/answerRefusal'
import { useOutbox } from '@/outbox/OutboxProvider'
import { printable } from '@/shared/printable'
import { teamLabelOf } from '../../model/decided'
import { placedOf } from '../../model/placedComment'
import { RefusedAnswer } from './RefusedAnswer'
import { SentCard } from './SentCard'
import { UnsentReceipt } from './UnsentReceipt'

export type RecoverAnswer = (key: string, draft: Draft) => void

function answeredFor(t: ReturnType<typeof useI18n>['t'], entry: DecisionEntry | undefined): string | undefined {
  const label = entry?.relayedFor?.label
  return label === undefined || label.trim() === '' ? undefined : t.desk.recent.answeredFor(printable(label))
}

interface LoggedReceiptProps {
  entry: DecisionEntry
  me: Me
  onRecover: RecoverAnswer
  onDiscard?: (choiceOnly: boolean) => void
  action?: ReactNode
}

/** The decision log provides the outcome and the signed words after the home node takes the answer. */
export function LoggedReceipt(props: LoggedReceiptProps) {
  const { t } = useI18n()
  return loggedCard(t, props)
}

function loggedCard(t: ReturnType<typeof useI18n>['t'], { me, entry, onRecover, onDiscard, action }: LoggedReceiptProps) {
  const text = t.requestParts
  const option = entry.choice === undefined ? undefined : (entry.choiceLabel ?? entry.request?.options.find((one) => one.key === entry.choice)?.text ?? entry.choice)
  const { state } = entry
  const forWhom = answeredFor(t, entry)
  const recovery = loggedAnswerRecovery(entry, me.account.id)
  if (recovery !== undefined) return (
    <RefusedAnswer org={entry.org} team={entry.team} teamLabel={teamLabelOf(me, entry)} recovery={recovery} onRecover={onDiscard ?? ((choiceOnly) => {
      const { body, place } = placedOf(entry.text)
      const key = requestKey(entry, { id: entry.request?.id ?? entry.target })
      onRecover(key, { choice: entry.choice ?? null, text: choiceOnly ? '' : body, ...(!choiceOnly && place !== undefined ? { place } : {}) })
    })}>
      {option === undefined ? null : <p>{text.receipt.choice(option)}</p>}
      {entry.text === '' ? null : <p>{entry.text}</p>}
      {forWhom === undefined ? null : <p>{forWhom}</p>}
    </RefusedAnswer>
  )
  if (state.kind === 'queued') return waitingCard(t, text.receipt.queued, text.receipt.queuedWhy, option, entry.text, action, forWhom)
  const sent = option !== undefined ? text.decidedOn(option) : entry.kind === 'answer' ? text.replied : text.commented
  const refused = option !== undefined ? text.notDecidedOn(option) : text.notSent
  return (
    <SentCard title={state.kind === 'refused' ? refused : sent} isFailed={state.kind === 'refused'} action={state.kind === 'refused' ? undefined : action}>
      {state.kind === 'refused' ? <small>{writeTail(t, 409, state.message)}</small> : null}
      {entry.text === '' ? null : <small>{entry.text}</small>}
      {forWhom === undefined ? null : <small>{forWhom}</small>}
    </SentCard>
  )
}

function waitingCard(t: ReturnType<typeof useI18n>['t'], title: string, reason: string, choice: string | undefined, note: string, action?: ReactNode, forWhom?: string) {
  return (
    <SentCard title={title} isWaiting action={action}>
      <small>{reason}</small>
      {choice === undefined ? null : <small>{t.requestParts.receipt.choice(choice)}</small>}
      {note === '' ? null : <small>{note}</small>}
      {forWhom === undefined ? null : <small>{forWhom}</small>}
    </SentCard>
  )
}

interface ReceiptCardProps {
  me: Me
  id: string
  choice: string | undefined
  note: string
  teamLabel: string
  onRecover: RecoverAnswer
  action?: ReactNode
}

/** Both open-request views read the same delivery evidence for an answer. */
export function ReceiptCard({ me, id, choice, note, teamLabel, onRecover, action }: ReceiptCardProps) {
  const { t } = useI18n()
  const outbox = useOutbox()
  const kept = outbox.entries.find((entry) => entry.id === id && entry.kind === 'answer')
  const entry = outbox.decisions.find((one) => one.id === id)
  const discard = (choiceOnly: boolean): void => outbox.discard(id, choiceOnly)
  if (entry !== undefined && (entry.state.kind !== 'refused' || kept === undefined || (kept.phase === 'failed' && loggedAnswerRecovery(entry, me.account.id) !== undefined))) {
    return loggedCard(t, { entry, me, onRecover, onDiscard: kept === undefined ? undefined : discard, action })
  }
  const words = t.requestParts.receipt
  if (kept === undefined) return waitingCard(t, words.unconfirmed, words.unconfirmedWhy, choice, note, action)
  if (kept.phase === 'sending' && kept.attempts === 0 && !outbox.isPaused) return waitingCard(t, words.sending, words.unconfirmedWhy, choice, note, action)
  return <UnsentReceipt entry={kept} choice={choice} note={note} teamLabel={teamLabel} isPaused={outbox.isPaused} recordedRefusal={entry?.state.kind === 'refused' ? entry.state.message : undefined} answeredFor={answeredFor(t, entry)} onRetry={() => outbox.sendAgain(id)} onDiscard={discard} />
}
