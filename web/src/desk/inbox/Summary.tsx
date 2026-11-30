import { Fragment } from 'react'
import { useI18n } from '../../i18n'

/** Stands for a number in the sentence while the sentence is cut at the numbers, so that a bar can take the place of each. */
export const SUMMARY_MARK = '\u0001'

/** The one sentence under the heading: how many requests are for the viewer, and how many members wait. A number not given yet is a bar; the rest of the sentence is the page's own. */
export function Summary({ requests, waiting }: { requests: number | null; waiting: number | null }) {
  const { t } = useI18n()
  if (requests !== null && waiting !== null) return <p className="inbox-summary">{t.desk.inbox.summary(String(requests), String(waiting))}</p>
  const parts = t.desk.inbox.summary(SUMMARY_MARK, SUMMARY_MARK).split(SUMMARY_MARK)
  const given = [requests, waiting]
  return (
    <p className="inbox-summary">
      {parts.map((part, index) => (
        <Fragment key={index}>
          {part}
          {index < parts.length - 1 ? given[index] === null || given[index] === undefined ? <span className="skeleton inbox-number" aria-hidden="true" /> : String(given[index]) : null}
        </Fragment>
      ))}
    </p>
  )
}
