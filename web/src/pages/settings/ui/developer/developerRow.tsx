import { useI18n } from '@/i18n'
import { useIsTrying } from '@/shared/lib/trials'
import { alwaysOffered, type SettingsRow } from '../../model/row'
import { DeveloperSection } from './DeveloperSection'
import '@/i18n/areas/settingsScreen'

function Value() {
  const words = useI18n().t.settingsScreen.values
  return <>{useIsTrying() ? words.on : words.off}</>
}

/** What is still tried out, for who asks for it. All of it is kept in this browser and takes effect at once. */
export const developerRow: SettingsRow = {
  id: 'developer',
  icon: 'code',
  group: 'look',
  title: (t) => t.settingsScreen.rows.developer,
  useOffer: alwaysOffered,
  Value,
  Detail: DeveloperSection,
}
