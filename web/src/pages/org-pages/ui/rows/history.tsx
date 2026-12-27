import { lazyPage } from '@/shared/lib/lazyPage'
import { useHistoryAccess } from '../history/useHistoryAccess'
import { ReadFailed, useOwnerOffer, useReadAgain, type PageRow, type RowContext } from '@/widgets/page-rows'
import '@/i18n/areas/settingsScreen'

/** The versions are fetched when the page is opened: the code of the org's pages is the part every page shares. */
const HistorySection = lazyPage(() => import('../history/HistorySection').then((section) => ({ default: section.HistorySection })))

/** The org's change history, for its owner: the org the address names is shown alone until an org is chosen; otherwise the orgs chosen on this page, or all. */
function Detail({ context }: { context: RowContext }) {
  const access = useHistoryAccess()
  const readAgain = useReadAgain(['me', 'about', 'history', 'history-access'])
  if (access.status === 'unknown') return <ReadFailed error={access.error} onRetry={readAgain} />
  return <HistorySection access={access} org={context.org} />
}

export const historyRow: PageRow = {
  id: 'history',
  icon: 'history',
  title: (t) => t.settingsScreen.rows.history,
  about: (t) => t.settingsScreen.about.history,
  useOffer: (context) => useOwnerOffer(context, useHistoryAccess()),
  Detail,
}
