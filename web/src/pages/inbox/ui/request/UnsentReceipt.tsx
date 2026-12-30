import '@/i18n/areas/inboxPage'
import '@/i18n/areas/requestParts'
import { writeTail } from '@/api/writeFailure'
import { useI18n } from '@/i18n'
import { canGiveBackChoiceOnly, noLongerWaitsForAnswer } from '@/outbox/answerRefusal'
import type { OutboxEntry } from '@/outbox/entry'
import { nextTryIn } from '@/outbox/nextTry'
import { FramedNotice } from '@/shared/ui/framed-notice'
import { PlainButton } from '@/shared/ui/plain-button'
import { useCurrentRequestRead } from './useCurrentRequestRead'

interface UnsentReceiptProps {
  entry: OutboxEntry
  choice: string | undefined
  note: string
  teamLabel: string
  isPaused: boolean
  recordedRefusal?: string | undefined
  answeredFor?: string | undefined
  onRetry: () => void
  onDiscard: (choiceOnly: boolean) => void
}

/** The kept answer remains here until it is taken by the node or given up. */
export function UnsentReceipt({ entry, choice, note, teamLabel, isPaused, recordedRefusal, answeredFor, onRetry, onDiscard }: UnsentReceiptProps) {
  const { t, fmt } = useI18n()
  const text = t.inboxPage.decided
  const words = t.requestParts.receipt
  const current = useCurrentRequestRead(entry.org, entry.team, () => onDiscard(false))
  const failed = entry.phase === 'failed'
  const isExpired = entry.isExpired === true
  const choiceOnly = canGiveBackChoiceOnly(entry)
  const needsCurrent = noLongerWaitsForAnswer(entry)
  const next = nextTryIn(entry, t, fmt.relative)
  const waiting = isPaused ? text.signInEnded : next === null ? text.retryingNow : text.retryingAt(next)
  const wordsRefused = teamLabel.trim() === '' ? words.wordsRefused : words.wordsRefusedBy(teamLabel)
  const title = !failed ? words.sending : isExpired ? words.expired : choiceOnly ? wordsRefused : needsCurrent ? words.notAccepted : words.failed
  const stopped = isExpired ? words.expiryReason : `${writeTail(t, entry.status, entry.reason, entry.code)} ${words.noDecision}`
  const showsRetryTime = !failed && !isPaused
  const failedReason = choiceOnly ? words.wordsWhy : needsCurrent ? words.currentWhy : stopped
  const reason = failed ? failedReason : showsRetryTime ? words.automaticRetry : waiting
  const loggedReason = recordedRefusal === undefined || recordedRefusal === entry.reason ? '' : ` ${writeTail(t, 409, recordedRefusal)}`
  const redo = choiceOnly ? words.chooseOnly : needsCurrent ? words.viewCurrent : t.requestParts.decideAgain
  const action = failed ? (
    <PlainButton look="outline" disabled={current.state === 'reading'} onClick={() => {
      if (needsCurrent && !choiceOnly) void current.read()
      else onDiscard(choiceOnly)
    }}>{redo}</PlainButton>
  ) : entry.phase === 'retrying' && !isPaused ? (
    <PlainButton look="outline" onClick={onRetry}>{t.requestParts.retry}</PlainButton>
  ) : undefined

  return (
    <FramedNotice title={title} reason={reason + loggedReason} isWaiting={!failed} actions={action}>
      {showsRetryTime ? <p>{waiting}</p> : null}
      {current.state === 'failed' ? <p role="status">{words.currentUnreadable}</p> : null}
      {choice === undefined ? null : <p>{words.choice(choice)}</p>}
      {note === '' ? null : <p>{note}</p>}
      {answeredFor === undefined ? null : <p>{answeredFor}</p>}
    </FramedNotice>
  )
}
