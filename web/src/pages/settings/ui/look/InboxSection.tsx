import { setConfirmBefore, useConfirmBefore } from '@/features/confirm-before'
import { useI18n } from '@/i18n'
import { Info } from '@/shared/ui/info'
import { SwitchRow } from '@/shared/ui/switch-row'
import { Section } from '../parts/Section'
import { LoadedConfirmPicture } from './LoadedConfirmPicture'
import '@/i18n/areas/settingsLook'

/** Whether a confirmation comes before a decision is signed: the same value as the confirmation's own "do not ask again". */
export function InboxSection() {
  const { t } = useI18n()
  const text = t.settingsLook
  const isOn = useConfirmBefore()
  return (
    <Section title={text.inbox} icon="inbox">
      <SwitchRow
        label={text.confirm.label}
        info={
          <Info label={text.confirm.about} isWide>
            <LoadedConfirmPicture /> <span className="settings-except">{text.confirm.except}</span>
          </Info>
        }
        checked={isOn}
        onChange={setConfirmBefore}
      />
    </Section>
  )
}
