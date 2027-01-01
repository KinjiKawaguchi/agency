import '@/i18n/areas/inboxPage'
import type { Me } from '@/api/clientApi'
import { writeTail } from '@/api/writeFailure'
import { failedAnswerAnchor, type FailedAnswer } from '@/entities/request'
import { useI18n } from '@/i18n'
import { compareNewestFirst } from '@/i18n/instant'
import { since } from '@/i18n/since'
import { Icon } from '@/icons/Icon'
import { useOutbox } from '@/entities/outbox'
import { printable } from '@/shared/printable'
import { isOutcomeUnknown } from '@/shared/refusalCode'
import { PlainButton } from '@/shared/ui/plain-button'
import { teamLabelOf } from '../../model/decided'
import './failed-answer.css'

interface FailedAnswerRowProps {
  me: Me
  entry: FailedAnswer
}

function FailedAnswerRow({ me, entry }: FailedAnswerRowProps) {
  const { t, fmt, locale } = useI18n()
  const { discard } = useOutbox()
  const text = t.inboxPage.decided
  const title = printable(entry.itemTitle)
  return (
    <li>
      <details id={failedAnswerAnchor(entry)}>
        <summary className="inbox-card">
          <span className="inbox-sign-mark"><Icon name="info" /></span>
          <span className="inbox-card-words">
            <span className="inbox-when">{since(entry.createdAt, { fmt, locale, justNow: t.time.justNow, yesterday: t.inboxPage.yesterday })}</span>
            <span className="inbox-title">{title}</span>
            <span className="inbox-sub">
              <span>{teamLabelOf(me, entry)}</span>
              <span className="failed-answer-label"><Icon name="info" />{isOutcomeUnknown(entry.code) ? text.unknown : t.inboxPage.failedReply}</span>
            </span>
          </span>
        </summary>
        <div className="failed-answer-details">
          <p className="decided-answer">
            <b>{entry.chosenLabel === undefined ? text.commentOnly : t.desk.recent.chose(entry.chosenLabel)}</b>
            {entry.text === '' ? null : ` ${entry.text}`}
          </p>
          {isOutcomeUnknown(entry.code) ? null : <p className="decided-detail">{entry.isExpired === true ? text.expired : text.refusedLead}</p>}
          {entry.isExpired === true ? null : <p className="decided-detail">{writeTail(t, entry.status, entry.reason, entry.code)}</p>}
          <p className="decided-detail">{entry.chosenLabel === undefined ? text.discardWordsNote : text.discardNote}</p>
          <div className="decided-acts">
            <PlainButton look="primary" aria-label={text.discardFor(title)} onClick={() => discard(entry.id)}>{text.discard}</PlainButton>
          </div>
        </div>
      </details>
    </li>
  )
}

interface FailedAnswerRowsProps {
  me: Me
  entries: readonly FailedAnswer[]
}

/** Each stopped answer keeps its own reason and discard control. A copy on this browser may outlast its request. */
export function FailedAnswerRows({ me, entries }: FailedAnswerRowsProps) {
  return (
    <ul className="failed-answer-rows">
      {entries.toSorted((a, b) => compareNewestFirst(a.createdAt, b.createdAt)).map((entry) => (
        <FailedAnswerRow key={entry.id} me={me} entry={entry} />
      ))}
    </ul>
  )
}
