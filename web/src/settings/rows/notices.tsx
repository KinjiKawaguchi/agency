import { DestinationsCard } from '../../notifications/DestinationsCard'
import { OsNoticesCard } from '../../notifications/OsNoticesCard'
import { InstallCard } from '../../pwa/InstallCard'
import { Skeleton } from '../../shared/Skeleton'
import { useI18n } from '../../i18n'
import { alwaysOffered, type SettingsContext, type SettingsRow } from '../row'
import '../../i18n/areas/settingsScreen'

/** On when this browser is subscribed to Web Push; a bar while that is read. */
function Value({ context }: { context: SettingsContext }) {
  const { t } = useI18n()
  const state = context.webPush.state.kind
  if (state === 'loading') return <Skeleton kind="short" />
  return <>{state === 'on' ? t.settingsScreen.values.on : t.settingsScreen.values.off}</>
}

function Detail({ context }: { context: SettingsContext }) {
  return (
    <>
      <OsNoticesCard webPush={context.webPush} />
      {context.isMember ? <DestinationsCard webPush={context.webPush} /> : null}
      <InstallCard />
    </>
  )
}

export const noticesRow: SettingsRow = {
  id: 'notices',
  group: 'notices',
  title: (t) => t.settingsScreen.rows.notices,
  about: (t) => t.settingsScreen.about.notices,
  useOffer: alwaysOffered,
  Value,
  Detail,
}
