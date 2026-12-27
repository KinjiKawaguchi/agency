import { useApi } from '@/api/context'
import { meQuery } from '@/api/queries'
import { errorOf } from '@/reading/reading'
import { useRead } from '@/reading/useRead'
import { offeredToMembers, ReadFailed, useReadAgain } from '@/widgets/page-rows'
import type { SettingsRow } from '../../model/row'
import { NodesSection } from './NodesSection'
import '@/i18n/areas/settingsScreen'

function Detail() {
  const me = useRead(meQuery(useApi()))
  const readAgain = useReadAgain(['me'])
  if (me.status === 'unreadable') return <ReadFailed error={errorOf(me.failures)} onRetry={readAgain} />
  return <NodesSection />
}

export const nodeRow: SettingsRow = {
  id: 'node',
  icon: 'home',
  title: (t) => t.settingsScreen.rows.node,
  useOffer: offeredToMembers,
  Detail,
}
