// reading-exception(2027-01-31, #1733): read with the query's own result, not yet through the reading type
import { useQuery } from '@tanstack/react-query'
import { lazy, Suspense } from 'react'
import { useApi } from '../../api/context'
import { aboutQuery, meQuery } from '../../api/queries'
import { useI18n } from '../../i18n'
import { HomeNodesCard } from '../../nodes/HomeNodesCard'
import { Skeleton } from '../../shared/Skeleton'
import { ReadFailed } from '../ReadFailed'
import { offeredToMembers, type SettingsRow } from '../row'
import '../../i18n/areas/settingsScreen'

/** The subscriptions come with their card and their words only when the row is opened: they are not part of the settings' weight. */
const NodeSubscriptions = lazy(() => import('./NodeSubscriptions').then((one) => ({ default: one.NodeSubscriptions })))

/** Whether the node answers: it has said who the viewer is. */
function Value() {
  const { t } = useI18n()
  const me = useQuery(meQuery(useApi()))
  if (me.data === undefined && me.error !== null) return <>{t.settingsScreen.values.unreadable}</>
  return me.data === undefined ? <Skeleton kind="short" /> : <>{t.settingsScreen.values.connected}</>
}

/** The node's address, its version, and whether it answers; only a number or a name the node gave is drawn, and a bar while it is read. */
function Facts() {
  const { t } = useI18n()
  const text = t.settingsScreen.node
  const api = useApi()
  const about = useQuery(aboutQuery(api))
  const me = useQuery(meQuery(api))
  const pending = <Skeleton kind="short" />
  return (
    <section className="device-card">
      <dl className="settings-facts">
        <div>
          <dt>{text.address}</dt>
          <dd>{window.location.host}</dd>
        </div>
        <div>
          <dt>{text.version}</dt>
          <dd>{about.data === undefined ? (about.error === null ? pending : t.settingsScreen.values.unreadable) : about.data.node}</dd>
        </div>
        <div>
          <dt>{text.state}</dt>
          <dd>{me.data === undefined ? (me.error === null ? pending : t.settingsScreen.values.unreadable) : t.settingsScreen.values.connected}</dd>
        </div>
      </dl>
    </section>
  )
}

function Detail() {
  const me = useQuery(meQuery(useApi()))
  if (me.data === undefined && me.error !== null) return <ReadFailed error={me.error} onRetry={() => void me.refetch()} />
  return (
    <>
      <Facts />
      <Suspense fallback={<Skeleton kind="short" />}>
        <NodeSubscriptions />
      </Suspense>
      <HomeNodesCard />
    </>
  )
}

export const nodeRow: SettingsRow = {
  id: 'node',
  group: 'connections',
  title: (t) => t.settingsScreen.rows.node,
  about: (t) => t.settingsScreen.about.node,
  useOffer: offeredToMembers,
  Value,
  Detail,
}
