import { useApi } from '@/api/context'
import { meQuery } from '@/api/queries'
import { onDemand, OnDemandPart } from '@/shared/lib/loading'
import { errorOf, useRead } from '@/shared/reading'
import { WaitingRows } from '@/shared/ui/waiting-rows'
import { offeredToMembers, ReadFailed, useReadAgain } from '@/widgets/page-rows'
import type { SettingsRow } from '../../model/row'
import '@/i18n/areas/settingsScreen'

/** The home nodes: loaded as their item is opened, so they are no part of the other items' weight. */
const nodesPart = onDemand(async () => (await import('./NodesSection')).NodesSection)

function Detail() {
  const me = useRead(meQuery(useApi()))
  const readAgain = useReadAgain(['me'])
  if (me.status === 'unreadable') return <ReadFailed error={errorOf(me.failures)} onRetry={readAgain} />
  return (
    <OnDemandPart source={nodesPart} shape={<WaitingRows count={1} />}>
      {(NodesSection) => <NodesSection />}
    </OnDemandPart>
  )
}

export const nodeRow: SettingsRow = {
  id: 'node',
  icon: 'home',
  title: (t) => t.settingsScreen.rows.node,
  useOffer: offeredToMembers,
  Detail,
}
