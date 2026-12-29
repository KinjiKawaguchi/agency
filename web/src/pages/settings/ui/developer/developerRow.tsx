import { onDemand, OnDemandPart } from '@/shared/lib/loading'
import { WaitingRows } from '@/shared/ui/waiting-rows'
import { alwaysOffered } from '@/widgets/page-rows'
import type { SettingsRow } from '../../model/row'
import '@/i18n/areas/settingsScreen'

const developerPart = onDemand(async () => (await import('./DeveloperSection')).DeveloperSection)

/** What is still tried out, for who asks for it. All of it is kept in this browser and takes effect at once. */
export const developerRow: SettingsRow = {
  id: 'developer',
  icon: 'code',
  title: (t) => t.settingsScreen.rows.developer,
  useOffer: alwaysOffered,
  Detail: ({ context }) => (
    <OnDemandPart source={developerPart} shape={<WaitingRows count={1} />}>
      {(DeveloperSection) => <DeveloperSection context={context} />}
    </OnDemandPart>
  ),
}
