import '@/i18n/areas/inboxPage'
import { useI18n } from '@/i18n'

interface Props {
  /** Some team could not be read, so the request may be in it. */
  isUnread: boolean
  /** Goes back to the list, where the list and the open request are not side by side (a phone). */
  onBack?: (() => void) | undefined
}

/** What the open request's place says when the request a link or a notification names is not on the desk: that it is not, and why it may not be. */
export function MissingRequest({ isUnread, onBack }: Props) {
  const { t } = useI18n()
  const text = t.inboxPage.detail
  return (
    <article className="inbox-item">
      {onBack === undefined ? null : (
        <button type="button" className="inbox-back" onClick={onBack}>
          <span aria-hidden="true">‹ </span>
          {text.back}
        </button>
      )}
      <p role="status">{isUnread ? text.missingUnread : text.missing}</p>
    </article>
  )
}
