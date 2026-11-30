import { useI18n } from '../i18n'
import { setConfirmBefore, useConfirmBefore } from './confirmBefore'

/** The row of the settings that says whether a confirmation comes before deciding; the same value as the confirmation's own "do not ask again". Kept here, with the screen of the devices that sign, until the settings screen is built. */
export function ConfirmBeforeCard() {
  const { t } = useI18n()
  const text = t.desk.inbox.settings
  const isOn = useConfirmBefore()
  return (
    <section className="device-card" aria-labelledby="confirm-before">
      <h2 className="sub-head" id="confirm-before">
        {text.title}
      </h2>
      <label className="inbox-skip">
        <input type="checkbox" role="switch" checked={isOn} onChange={(event) => setConfirmBefore(event.target.checked)} />
        <span>
          <strong>{text.label}</strong>
          <br />
          <span className="muted">{isOn ? text.onNote : text.offNote}</span>
        </span>
      </label>
      <p className="muted">{text.hint}</p>
    </section>
  )
}
