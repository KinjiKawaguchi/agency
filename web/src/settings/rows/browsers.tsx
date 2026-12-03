// reading-exception(2027-01-31, #1733): read with the query's own result, not yet through the reading type
import { useQuery } from '@tanstack/react-query'
import { useApi } from '../../api/context'
import { devicesQuery } from '../../api/queries'
import { BrowsersSettings } from '../../device/DevicesPage'
import { ReadFailed } from '../ReadFailed'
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

/** The list is read by the part that draws it too (the same query, so once); a failure of it is the row's own, with a way to read it again. */
function Detail() {
  const devices = useQuery(devicesQuery(useApi()))
  if (devices.data === undefined && devices.error !== null) return <ReadFailed error={devices.error} onRetry={() => void devices.refetch()} />
  return <BrowsersSettings />
}

export const browsersRow: SettingsRow = {
  id: 'browsers',
  group: 'security',
  title: (t) => t.settingsScreen.rows.browsers,
  about: (t) => t.settingsScreen.about.browsers,
  useOffer: alwaysOffered,
  Value,
  Detail,
}
