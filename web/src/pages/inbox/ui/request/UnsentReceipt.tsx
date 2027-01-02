import '@/i18n/areas/inboxPage'
import '@/i18n/areas/requestParts'
import type { ReactNode } from 'react'
import { writeTail } from '@/api/writeFailure'
import { useI18n } from '@/i18n'
import { Icon } from '@/icons/Icon'
import { keptAnswerRecovery, type OutboxEntry } from '@/entities/outbox'
import { nextTryIn } from '../../model/nextTry'
import { isOutcomeUnknown } from '@/shared/refusalCode'
import { FramedNotice } from '@/shared/ui/framed-notice'
import { PlainButton } from '@/shared/ui/plain-button'
import { RefusedAnswer } from './RefusedAnswer'

interface UnsentReceiptProps {
  entry: OutboxEntry
  choice: string | undefined
  note: string
  teamLabel: string
  isPaused: boolean
  /** The refusal the home node's log has of it. */
  recordedRefusal?: { message: string; code?: string | undefined } | undefined
  answeredFor?: string | undefined
  nextRequest?: ReactNode
  onRetry: () => void
  onDiscard: (choiceOnly: boolean) => void
}

/** The kept answer remains here until it is taken by the node or given up. */
export function UnsentReceipt({ entry, choice, note, teamLabel, isPaused, recordedRefusal, answeredFor, nextRequest, onRetry, onDiscard }: UnsentReceiptProps) {
  const { t, fmt } = useI18n()
  const text = t.inboxPage.decided
  const words = t.requestParts.receipt
  const failed = entry.phase === 'failed'
  const isExpired = entry.isExpired === true
  const recovery = keptAnswerRecovery(entry)
  const detail = <>{choice === undefined ? null : <p>{words.choice(choice)}</p>}{note === '' ? null : <p>{note}</p>}{answeredFor === undefined ? null : <p>{answeredFor}</p>}</>
  if (recovery !== undefined) return <RefusedAnswer org={entry.org} team={entry.team} teamLabel={teamLabel} recovery={recovery} onRecover={onDiscard}>{detail}</RefusedAnswer>
  const next = nextTryIn(entry, t, fmt.relative)
  const waiting = isPaused ? text.signInEnded : next === null ? text.retryingNow : text.retryingAt(next)
  // One report that nobody can know it is enough: no other reason then says that it was not accepted or did not arrive.
  const isUnknown = isOutcomeUnknown(entry.code) || isOutcomeUnknown(recordedRefusal?.code)
  const title = !failed ? words.sending : isUnknown ? text.unknown : isExpired ? words.expired : words.failed
  const stopped = isUnknown ? t.app.writeRefusal.envelopeCutShort : isExpired ? words.expiryReason : writeTail(t, entry.status, entry.reason, entry.code)
  const showsRetryTime = !failed && !isPaused
  const reason = failed ? stopped : showsRetryTime ? words.automaticRetry : waiting
  const loggedReason = isUnknown || recordedRefusal === undefined || recordedRefusal.message === entry.reason ? '' : ` ${writeTail(t, 409, recordedRefusal.message, recordedRefusal.code)}`
  const action = failed ? (
    <PlainButton look="outline" onClick={() => onDiscard(false)}>{t.requestParts.decideAgain}</PlainButton>
  ) : entry.phase === 'retrying' && !isPaused ? (
    <PlainButton look="outline" onClick={onRetry}>{t.requestParts.retry}</PlainButton>
  ) : undefined

  return (
    <FramedNotice title={title} reason={reason + loggedReason} isWaiting={!failed} plainMark={!isPaused && recordedRefusal === undefined ? <Icon name="info" /> : undefined} actions={nextRequest === undefined ? action : <>{action}{nextRequest}</>}>
      {showsRetryTime ? <p>{waiting}</p> : null}
      {detail}
    </FramedNotice>
  )
}
