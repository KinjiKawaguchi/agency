import { lazy, Suspense, type ReactNode } from 'react'
import { useApi } from '../../api/context'
import { aboutQuery, meQuery } from '../../api/queries'
import { useI18n } from '../../i18n'
import { HomeNodesCard } from '../../nodes/HomeNodesCard'
import { errorOf, type Reading } from '../../reading/reading'
import { useRead } from '../../reading/useRead'
import { Skeleton } from '../../shared/Skeleton'
import { ReadFailed } from '../ReadFailed'
import { offeredToMembers, type SettingsRow } from '../row'
import { useReadAgain } from './ownerOffer'
import '../../i18n/areas/settingsScreen'

/** The subscriptions come with their card and their words only when the row is opened: they are not part of the settings' weight. */
const NodeSubscriptions = lazy(() => import('./NodeSubscriptions').then((one) => ({ default: one.NodeSubscriptions })))

/** Whether the node answers: it has said who the viewer is. */
function Value() {
  const { t } = useI18n()
  const me = useRead(meQuery(useApi()))
  if (me.status === 'unreadable') return <>{t.settingsScreen.values.unreadable}</>
  return me.status === 'complete' ? <>{t.settingsScreen.values.connected}</> : <Skeleton kind="short" />
}

/** The node's address, its version, and whether it answers; only a number or a name the node gave is drawn, and a bar while it is read. */
function Facts() {
  const { t } = useI18n()
  const text = t.settingsScreen.node
  const api = useApi()
  const about = useRead(aboutQuery(api))
  const me = useRead(meQuery(api))
  // What a fact says: its value once it is read, that it could not be, or a bar while it is read.
  const say = <T,>(reading: Reading<T>, whole: (value: T) => string): ReactNode =>
    reading.status === 'complete' ? whole(reading.value) : reading.status === 'unreadable' ? t.settingsScreen.values.unreadable : <Skeleton kind="short" />
  return (
    <section className="device-card">
      <dl className="settings-facts">
        <div>
          <dt>{text.address}</dt>
          <dd>{window.location.host}</dd>
        </div>
        <div>
          <dt>{text.version}</dt>
          <dd>{say(about, (answer) => answer.node)}</dd>
        </div>
        <div>
          <dt>{text.state}</dt>
          <dd>{say(me, () => t.settingsScreen.values.connected)}</dd>
        </div>
      </dl>
    </section>
  )
}

function Detail() {
  const me = useRead(meQuery(useApi()))
  const readAgain = useReadAgain(['me'])
  if (me.status === 'unreadable') return <ReadFailed error={errorOf(me.failures)} onRetry={readAgain} />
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
