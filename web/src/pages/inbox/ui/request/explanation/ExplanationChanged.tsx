import '@/i18n/areas/requestText'
import { useI18n } from '@/i18n'
import { Icon } from '@/icons/Icon'
import { FramedNotice } from '@/shared/ui/framed-notice'
import { PlainButton } from '@/shared/ui/plain-button'

/**
 * Said when the runtime has replaced the explanation while the owner has the request open: the signature does not cover what the owner read, so the change is shown before they
 * decide, and what sends waits until they say they have read it. The new explanation is already shown below the notice.
 */
export function ExplanationChanged({ onRead }: { onRead: () => void }) {
  const { t } = useI18n()
  const text = t.requestText.explanation
  return (
    <FramedNotice title={text.changedTitle} reason={text.changedBeforeDecision} isWaiting plainMark={<Icon name="info" />} actions={<PlainButton look="outline" onClick={onRead}>{text.changedRead}</PlainButton>} />
  )
}
