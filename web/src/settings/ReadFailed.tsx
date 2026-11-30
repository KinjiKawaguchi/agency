import { failureText } from '../api/failure'
import { useI18n } from '../i18n'
import '../i18n/areas/settingsScreen'

/** What an open row says when the node did not give what it shows: that it could not be read, why, and a way to read it again. */
export function ReadFailed({ error, onRetry }: { error: Error; onRetry: () => void }) {
  const { t } = useI18n()
  const text = t.settingsScreen.failed
  return (
    <section className="device-card" role="alert">
      <p>{text.title}</p>
      <p className="muted">{failureText(t, error)}</p>
      <button className="btn" type="button" onClick={onRetry}>
        {text.retry}
      </button>
    </section>
  )
}
