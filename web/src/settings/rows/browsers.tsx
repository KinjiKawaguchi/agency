import { useQuery } from '@tanstack/react-query'
import { useApi } from '../../api/context'
import { devicesQuery } from '../../api/queries'
import { BrowsersSettings } from '../../device/DevicesPage'
import { Skeleton } from '../../shared/Skeleton'
import { alwaysOffered, type SettingsRow } from '../row'
import { useI18n } from '../../i18n'
import '../../i18n/areas/devicesPage'
import '../../i18n/areas/settingsScreen'

/** The browsers and apps that sign: how many the account has, from the node's list. */
function Value() {
  const { t } = useI18n()
  const devices = useQuery(devicesQuery(useApi()))
  if (devices.error !== null && devices.data === undefined) return <>{t.settingsScreen.values.unreadable}</>
  if (devices.data === undefined) return <Skeleton kind="short" />
  const ids = new Set(devices.data.orgs.flatMap((org) => org.devices.map((device) => device.id)))
  return <>{t.settingsScreen.values.count(ids.size)}</>
}

export const browsersRow: SettingsRow = {
  id: 'browsers',
  group: 'security',
  title: (t) => t.settingsScreen.rows.browsers,
  about: (t) => t.settingsScreen.about.browsers,
  useOffer: alwaysOffered,
  Value,
  Detail: BrowsersSettings,
}
