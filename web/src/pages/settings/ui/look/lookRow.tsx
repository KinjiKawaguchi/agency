import { alwaysOffered } from '@/widgets/page-rows'
import type { SettingsRow } from '../../model/row'
import { DisplaySection } from './DisplaySection'
import { InboxSection } from './InboxSection'
import { InputSection } from './InputSection'
import '@/i18n/areas/settingsLook'

/** What each holds is kept in this browser and takes effect at once, so there is nothing to save and nothing to wait for. */
function Detail() {
  return (
    <div className="settings-look">
      <DisplaySection />
      <InputSection />
      <InboxSection />
    </div>
  )
}

export const lookRow: SettingsRow = {
  id: 'look',
  icon: 'display',
  title: (t) => t.settingsLook.title,
  useOffer: alwaysOffered,
  Detail,
}
