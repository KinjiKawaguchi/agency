import { useI18n } from '../../../i18n'

/**
 * Said when the runtime has replaced the explanation while the owner has the request open: the signature does not cover what the owner read, so the change is shown before they
 * decide, and what sends waits until they say they have read it. It is a plain frame with a dashed line and one button, not an alert of the app, and the new explanation stands
 * below it, already shown.
 */
export function ExplanationChanged({ onRead }: { onRead: () => void }) {
  const { t } = useI18n()
  const text = t.desk.inbox.explanation
  return (
    <p className="inbox-exp-changed" role="status">
      <span>{text.changed}</span>
      <button type="button" className="btn quiet" onClick={onRead}>
        {text.changedRead}
      </button>
    </p>
  )
}
