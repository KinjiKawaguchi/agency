import '@/i18n/areas/inboxPage'
import '@/i18n/areas/requestParts'
import type { ReactNode } from 'react'
import type { DecisionEntry, Me } from '@/api/clientApi'
import { answerKey, requestKey } from '@/api/teams'
import { waitOf } from '@/api/waitsOn'
import { writeTail } from '@/api/writeFailure'
import type { Draft } from '@/entities/draft'
import { useI18n } from '@/i18n'
import { loggedAnswerRecovery, useOutbox } from '@/entities/outbox'
import { printable } from '@/shared/printable'
import { isOutcomeUnknown } from '@/shared/refusalCode'
import { teamLabelOf } from '../../model/decided'
import { placedOf } from '../../model/placedComment'
import { RefusedAnswer } from './RefusedAnswer'
import { SentCard } from './SentCard'
import { UnsentReceipt } from './UnsentReceipt'

export type RecoverAnswer = (key: string, draft: Draft, id: string) => void

function answeredFor(t: ReturnType<typeof useI18n>['t'], entry: DecisionEntry | undefined): string | undefined {
  const label = entry?.relayedFor?.label
  return label === undefined || label.trim() === '' ? undefined : t.desk.recent.answeredFor(printable(label))
}

interface LoggedReceiptProps {
  entry: DecisionEntry
  me: Me
  onRecover: RecoverAnswer
  itemKey?: string
  onDiscard?: (choiceOnly: boolean) => void
  action?: ReactNode
}

/** The decision log provides the outcome and the signed words after the home node takes the answer. */
export function LoggedReceipt(props: LoggedReceiptProps) {
  const { t } = useI18n()
  return loggedCard(t, props)
}

function loggedCard(t: ReturnType<typeof useI18n>['t'], { me, entry, itemKey, onRecover, onDiscard, action }: LoggedReceiptProps) {
  const text = t.requestParts
  const option = entry.choice === undefined ? undefined : (entry.choiceLabel ?? entry.request?.options.find((one) => one.key === entry.choice)?.text ?? entry.choice)
  const { state } = entry
  const forWhom = answeredFor(t, entry)
  const unknown = state.kind === 'refused' && isOutcomeUnknown(state.code) ? t.inboxPage.decided.unknown : undefined
  const recovery = loggedAnswerRecovery(entry, me.account.id)
  if (recovery !== undefined && state.kind === 'refused') return (
    <RefusedAnswer org={entry.org} team={entry.team} teamLabel={teamLabelOf(me, entry)} recovery={recovery} title={unknown} reason={writeTail(t, 409, state.message, state.code)} next={action} onRecover={onDiscard ?? ((choiceOnly) => {
      const { body, place } = placedOf(entry.text)
      const key = itemKey ?? loggedRequestKey(entry)
      onRecover(key, { choice: entry.choice ?? null, text: choiceOnly ? '' : body, ...(!choiceOnly && place !== undefined ? { place } : {}) }, entry.id)
    })}>
      {option === undefined ? null : <p>{text.receipt.choice(option)}</p>}
      {entry.text === '' ? null : <p>{entry.text}</p>}
      {forWhom === undefined ? null : <p>{forWhom}</p>}
    </RefusedAnswer>
  )
  if (state.kind === 'queued') return waitingCard(t, { title: text.receipt.queued, reason: waitOf(state.waitsOn)?.part === 'teamNode' ? text.receipt.teamNodeSilent : text.receipt.queuedWhy, choice: option, note: entry.text, action, forWhom })
  const sent = option !== undefined ? text.decidedOn(option) : entry.kind === 'answer' ? text.replied : text.commented
  const refused = unknown ?? (option !== undefined ? text.notDecidedOn(option) : text.notSent)
  return (
    <SentCard title={state.kind === 'refused' ? refused : sent} isFailed={state.kind === 'refused'} action={state.kind === 'refused' ? undefined : action}>
      {state.kind === 'refused' ? <small>{writeTail(t, 409, state.message, state.code)}</small> : null}
      {entry.text === '' ? null : <small>{entry.text}</small>}
      {forWhom === undefined ? null : <small>{forWhom}</small>}
    </SentCard>
  )
}

function loggedRequestKey(entry: DecisionEntry): string {
  if (entry.request !== undefined) return requestKey(entry, entry.request)
  if (entry.kind === 'answer') return requestKey(entry, { id: entry.target })
  return answerKey(entry, entry)
}

interface Waiting {
  title: string
  reason: string
  choice: string | undefined
  note: string
  action?: ReactNode
  forWhom?: string | undefined
  isHeldUp?: boolean
}

function waitingCard(t: ReturnType<typeof useI18n>['t'], { title, reason, choice, note, action, forWhom, isHeldUp = false }: Waiting) {
  return (
    <SentCard title={title} isWaiting isHeldUp={isHeldUp} action={action}>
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
  itemKey: string
  choice: string | undefined
  note: string
  /** The device still signs it: neither the outbox nor the log has it. */
  isSigning?: boolean | undefined
  teamLabel: string
  onRecover: RecoverAnswer
  action?: ReactNode
}

/** Both open-request views read the same delivery evidence for an answer. */
export function ReceiptCard({ me, id, itemKey, choice, note, isSigning = false, teamLabel, onRecover, action }: ReceiptCardProps) {
  const { t } = useI18n()
  const outbox = useOutbox()
  const kept = outbox.entries.find((entry) => entry.id === id && entry.kind === 'answer')
  const entry = outbox.decisions.find((one) => one.id === id)
  const discard = (choiceOnly: boolean): void => outbox.discard(id, choiceOnly)
  const recovery = entry === undefined ? undefined : loggedAnswerRecovery(entry, me.account.id)
  if (entry !== undefined && (entry.state.kind !== 'refused' || kept?.phase !== 'failed' || recovery !== 'again')) {
    return loggedCard(t, { entry, me, itemKey, onRecover, onDiscard: kept === undefined ? undefined : discard, action })
  }
  const words = t.requestParts.receipt
  if (isSigning) return waitingCard(t, { title: words.sending, reason: words.unconfirmedWhy, choice, note, action })
  if (kept === undefined) return waitingCard(t, { title: words.unconfirmed, reason: words.unconfirmedWhy, choice, note, action })
  // An ended sign-in counts as no try. The card that says it is being sent stays, with the reason it waits for now, so that a selection or the keyboard's place in it is not lost.
  if (kept.phase === 'sending' && kept.attempts === 0) {
    const isHeldUp = outbox.isPaused
    return waitingCard(t, { title: words.sending, reason: isHeldUp ? t.inboxPage.decided.signInEnded : words.unconfirmedWhy, choice, note, action, isHeldUp })
  }
  return <UnsentReceipt entry={kept} choice={choice} note={note} teamLabel={teamLabel} isPaused={outbox.isPaused} recordedRefusal={entry?.state.kind === 'refused' ? entry.state.message : undefined} answeredFor={answeredFor(t, entry)} nextRequest={recovery === undefined ? undefined : action} onRetry={() => outbox.sendAgain(id)} onDiscard={discard} />
}
