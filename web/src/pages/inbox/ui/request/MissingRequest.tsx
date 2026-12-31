import '@/i18n/areas/inboxPage'
import { useI18n } from '@/i18n'
import { DeferredFramedNotice } from '@/shared/ui/deferred-framed-notice'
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
  const title = isUnread || onBack === undefined ? text.notFound : text.gone
  const reason = isUnread ? text.missingUnread : onBack === undefined ? text.missing : text.goneWhy
  const action = onBack === undefined ? undefined : <PlainButton look="outline" onClick={onBack}>{text.backToList}</PlainButton>
  return (
    <article className="inbox-item">
      <DeferredFramedNotice title={title} reason={reason} actions={action} />
    </article>
  )
}
