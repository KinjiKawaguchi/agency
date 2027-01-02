import '@/i18n/areas/inboxPage'
import { useI18n } from '@/i18n'
import { Icon } from '@/icons/Icon'
import { isOutcomeUnknown } from '@/shared/refusalCode'

/** The mark of an answer that is kept in this browser and cannot go: one that may have taken effect is not told as one that was not sent. */
export function FailedAnswerLabel({ code }: { code: string | undefined }) {
  const text = useI18n().t.inboxPage
  const isUnknown = isOutcomeUnknown(code)
  return <span className="failed-answer-label" data-kind={isUnknown ? 'unknown' : 'unsent'}><Icon name="info" />{isUnknown ? text.decided.unknown : text.failedReply}</span>
}
