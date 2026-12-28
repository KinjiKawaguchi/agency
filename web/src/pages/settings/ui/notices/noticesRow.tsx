import { alwaysOffered } from '@/widgets/page-rows'
import type { SettingsContext, SettingsRow } from '../../model/row'
import { BrowserSection } from './BrowserSection'
import { DestinationsSection } from './DestinationsSection'
import '@/i18n/areas/settingsNotices'

function Detail({ context }: { context: SettingsContext }) {
  return (
    <div>
      <BrowserSection webPush={context.webPush} />
      {context.isMember ? <DestinationsSection webPush={context.webPush} /> : null}
    </div>
  )
}

export const noticesRow: SettingsRow = {
  id: 'notices',
  icon: 'bell',
  title: (t) => t.settingsNotices.title,
  useOffer: alwaysOffered,
  Detail,
}
