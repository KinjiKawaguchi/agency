import { lazy, Suspense } from 'react'
import { useApi } from '@/api/context'
import { meQuery } from '@/api/queries'
import { useI18n } from '@/i18n'
import { errorOf } from '@/reading/reading'
import { useRead } from '@/reading/useRead'
import { Skeleton } from '@/shared/Skeleton'
import { offeredToMembers, type SettingsRow } from '../../model/row'
import { ReadFailed } from '../ReadFailed'
import { useReadAgain } from '../rows/ownerOffer'
import { NodesSection } from './NodesSection'
import '@/i18n/areas/settingsScreen'

/** The subscriptions come with their card and their words only when the row is opened: they are not part of the settings' weight. */
const NodeSubscriptions = lazy(() => import('./NodeSubscriptions').then((one) => ({ default: one.NodeSubscriptions })))

/** Whether the node answers: it has said who the viewer is. */
function Value() {
  const { t } = useI18n()
  const me = useRead(meQuery(useApi()))
  if (me.status === 'unreadable') return <>{t.settingsScreen.values.unreadable}</>
  return me.status === 'complete' ? <>{t.settingsScreen.values.connected}</> : <Skeleton kind="short" />
}

function Detail() {
  const me = useRead(meQuery(useApi()))
  const readAgain = useReadAgain(['me'])
  if (me.status === 'unreadable') return <ReadFailed error={errorOf(me.failures)} onRetry={readAgain} />
  return (
    <div>
      <NodesSection />
      <Suspense fallback={<Skeleton kind="short" />}>
        <NodeSubscriptions />
      </Suspense>
    </div>
  )
}

export const nodeRow: SettingsRow = {
  id: 'node',
  icon: 'home',
  group: 'connections',
  title: (t) => t.settingsScreen.rows.node,
  useOffer: offeredToMembers,
  Value,
  Detail,
}
