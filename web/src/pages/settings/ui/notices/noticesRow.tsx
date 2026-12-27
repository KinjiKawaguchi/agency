import { useI18n } from '@/i18n'
import { useOsNotices } from '@/notifications/osChoice'
import { Skeleton } from '@/shared/Skeleton'
import { alwaysOffered, type SettingsContext, type SettingsRow } from '../../model/row'
import { browserNotices } from './browserNotices'
import { BrowserSection } from './BrowserSection'
import { DestinationsSection } from './DestinationsSection'
import '@/i18n/areas/settingsNotices'
import '@/i18n/areas/settingsScreen'

/** Whether this browser is told what is new; a bar while that is read. */
function Value({ context }: { context: SettingsContext }) {
  const { t } = useI18n()
  const now = browserNotices(useOsNotices(), context.webPush)
  const words = t.settingsScreen.values
  if (now.kind === 'loading') return <Skeleton kind="short" />
  if (now.kind === 'unread') return <>{words.unreadable}</>
  return <>{now.isOn ? words.on : words.off}</>
}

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
  group: 'notices',
  title: (t) => t.settingsNotices.title,
  useOffer: alwaysOffered,
  Value,
  Detail,
}
