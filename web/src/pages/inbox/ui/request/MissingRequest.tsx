import '@/i18n/areas/inboxPage'
import { useI18n } from '@/i18n'
import { Trouble } from '@/shared/ui/trouble'
import { PlainButton } from '@/shared/ui/plain-button'

interface Props {
  /** Some team could not be read, so the request may be in it. */
  isUnread: boolean
  /** The inbox offers a return to the list. A side panel has its own close button. */
  onBack?: (() => void) | undefined
}

/** What the open request's place says when the request a link or a notification names is not on the desk: that it is not, and why it may not be. */
export function MissingRequest({ isUnread, onBack }: Props) {
  const { t } = useI18n()
  const text = t.inboxPage.detail
  return (
    <article className="inbox-item">
      {onBack !== undefined && !isUnread ? (
        <Trouble what={text.gone} label={text.gone} act={{ word: text.backToList, press: onBack }}>
          {text.goneWhy}
        </Trouble>
      ) : (
        <>
          <p role="status">{isUnread ? text.missingUnread : text.missing}</p>
          {onBack === undefined ? null : <PlainButton look="outline" onClick={onBack}>{text.backToList}</PlainButton>}
        </>
      )}
    </article>
  )
}
