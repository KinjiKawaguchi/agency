import { lazyPage } from '@/shared/lib/lazyPage'
import { useHistoryAccess } from '@/history/useHistoryAccess'
import { ReadFailed } from '../ReadFailed'
import type { SettingsContext, SettingsRow } from '../../model/row'
import { useOwnerOffer, useReadAgain } from './ownerOffer'
import '@/i18n/areas/settingsScreen'

/** The versions are fetched when the row is opened: the code of the settings is the part every row shares. */
const HistorySection = lazyPage(() => import('@/history/HistorySection').then((section) => ({ default: section.HistorySection })))

/** The org's change history, for its owner: the org the address names is shown alone until an org is chosen; otherwise the orgs chosen on this row's screen, or all. */
function Detail({ context }: { context: SettingsContext }) {
  const access = useHistoryAccess()
  const readAgain = useReadAgain(['me', 'about', 'history', 'history-access'])
  if (access.status === 'unknown') return <ReadFailed error={access.error} onRetry={readAgain} />
  return <HistorySection access={access} org={context.org} />
}

export const historyRow: SettingsRow = {
  id: 'history',
  icon: 'history',
  group: 'org',
  title: (t) => t.settingsScreen.rows.history,
  about: (t) => t.settingsScreen.about.history,
  useOffer: (context) => useOwnerOffer(context, useHistoryAccess()),
  // The node's answer does not say which version is the latest (it pages from the oldest), so the row says nothing of it.
  Value: () => null,
  Detail,
}
