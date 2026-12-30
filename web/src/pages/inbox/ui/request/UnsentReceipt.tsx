import '@/i18n/areas/inboxPage'
import '@/i18n/areas/requestParts'
import { writeTail } from '@/api/writeFailure'
import { useI18n } from '@/i18n'
import { canGiveBackChoiceOnly, noLongerWaitsForAnswer } from '@/outbox/answerRefusal'
import type { OutboxEntry } from '@/outbox/entry'
import { nextTryIn } from '@/outbox/nextTry'
import { FramedNotice } from '@/shared/ui/framed-notice'
import { PlainButton } from '@/shared/ui/plain-button'

interface UnsentReceiptProps {
  entry: OutboxEntry
  choice: string | undefined
  note: string
  isPaused: boolean
  recordedRefusal?: string | undefined
  answeredFor?: string | undefined
  onRetry: () => void
  onDiscard: (choiceOnly: boolean) => void
}

/** The kept answer remains here until it is taken by the node or given up. */
export function UnsentReceipt({ entry, choice, note, isPaused, recordedRefusal, answeredFor, onRetry, onDiscard }: UnsentReceiptProps) {
  const { t, fmt } = useI18n()
  const text = t.inboxPage.decided
  const words = t.requestParts.receipt
  const failed = entry.phase === 'failed'
  const isExpired = entry.isExpired === true
  const choiceOnly = canGiveBackChoiceOnly(entry)
  const needsCurrent = noLongerWaitsForAnswer(entry)
  const next = nextTryIn(entry, t, fmt.relative)
  const waiting = isPaused ? text.signInEnded : next === null ? text.retryingNow : text.retryingAt(next)
  const title = !failed ? words.sending : isExpired ? words.expired : choiceOnly ? words.wordsRefused : needsCurrent ? words.notAccepted : words.failed
  const stopped = isExpired ? words.expiryReason : `${writeTail(t, entry.status, entry.reason, entry.code)} ${words.noDecision}`
  const reason = failed ? choiceOnly ? words.wordsWhy : needsCurrent ? words.currentWhy : stopped : waiting
  const loggedReason = recordedRefusal === undefined || recordedRefusal === entry.reason ? '' : ` ${writeTail(t, 409, recordedRefusal)}`
  const redo = choiceOnly ? words.chooseOnly : needsCurrent ? words.viewCurrent : t.requestParts.decideAgain
  const action = failed ? (
    <PlainButton look="outline" onClick={() => onDiscard(choiceOnly)}>{redo}</PlainButton>
  ) : entry.phase === 'retrying' && !isPaused ? (
    <PlainButton look="outline" onClick={onRetry}>{t.requestParts.retry}</PlainButton>
  ) : undefined

  return (
    <FramedNotice title={title} reason={reason + loggedReason} isWaiting={!failed} actions={action}>
      {choice === undefined ? null : <p>{words.choice(choice)}</p>}
      {note === '' ? null : <p>{note}</p>}
      {answeredFor === undefined ? null : <p>{answeredFor}</p>}
    </FramedNotice>
  )
}
