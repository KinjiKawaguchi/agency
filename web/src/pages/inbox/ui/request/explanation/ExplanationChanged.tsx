import '@/i18n/areas/requestText'
import { useI18n } from '@/i18n'
import { PlainButton } from '@/shared/ui/plain-button'

/**
 * Said when the runtime has replaced the explanation while the owner has the request open: the signature does not cover what the owner read, so the change is shown before they
 * decide, and what sends waits until they say they have read it. It is a plain frame with a dashed line and one button, not an alert of the app, and the new explanation stands
 * below it, already shown.
 */
export function ExplanationChanged({ onRead }: { onRead: () => void }) {
  const { t } = useI18n()
  const text = t.requestText.explanation
  return (
    <p className="inbox-exp-changed" role="status">
      <span>{text.changed}</span>
      <PlainButton look="outline" onClick={onRead}>
        {text.changedRead}
      </PlainButton>
    </p>
  )
}
