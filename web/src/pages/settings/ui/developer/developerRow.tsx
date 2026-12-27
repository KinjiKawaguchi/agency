import { alwaysOffered } from '@/widgets/page-rows'
import type { SettingsRow } from '../../model/row'
import { DeveloperSection } from './DeveloperSection'
import '@/i18n/areas/settingsScreen'

/** What is still tried out, for who asks for it. All of it is kept in this browser and takes effect at once. */
export const developerRow: SettingsRow = {
  id: 'developer',
  icon: 'code',
  title: (t) => t.settingsScreen.rows.developer,
  useOffer: alwaysOffered,
  Detail: DeveloperSection,
}
