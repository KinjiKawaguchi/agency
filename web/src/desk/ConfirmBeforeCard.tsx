import { useI18n } from '../i18n'
import { SwitchRow } from '../shared/ui/switch-row'
import { setConfirmBefore, useConfirmBefore } from './confirmBefore'

/** The row of the settings that says whether a confirmation comes before deciding; the same value as the confirmation's own "do not ask again". Kept here, with the screen of the devices that sign, until the settings screen is built. */
export function ConfirmBeforeCard() {
  const { t } = useI18n()
  const text = t.desk.inbox.settings
  const isOn = useConfirmBefore()
  return (
    <section className="device-card">
      <SwitchRow label={text.label} note={isOn ? text.onNote : text.offNote} checked={isOn} onChange={setConfirmBefore} />
      <p className="muted">{text.hint}</p>
    </section>
  )
}
