import { useState } from 'react'
import { lazyPage } from '../../app/lazyPage'
import { useHistoryAccess } from '../../history/useHistoryAccess'
import { ReadFailed } from '../ReadFailed'
import type { SettingsContext, SettingsRow } from '../row'
import { useOwnerOffer, useReadAgain } from './ownerOffer'
import '../../i18n/areas/settingsScreen'

/** The versions are fetched when the row is opened: the code of the settings is the part every row shares. */
const HistorySection = lazyPage(() => import('../../history/HistorySection').then((section) => ({ default: section.HistorySection })))

/** The org's change history, for its owner: the picker of the org is this row's own state, starting at the org the address names. */
function Detail({ context }: { context: SettingsContext }) {
  const [org, setOrg] = useState<string | undefined>(context.org)
  const access = useHistoryAccess()
  const readAgain = useReadAgain(['me', 'about', 'history', 'history-access'])
  if (access.status === 'unknown') return <ReadFailed error={access.error} onRetry={readAgain} />
  return <HistorySection access={access} org={org} onChange={setOrg} />
}

export const historyRow: SettingsRow = {
  id: 'history',
  group: 'org',
  title: (t) => t.settingsScreen.rows.history,
  about: (t) => t.settingsScreen.about.history,
  useOffer: (context) => useOwnerOffer(context, useHistoryAccess()),
  // The node's answer does not say which version is the latest (it pages from the oldest), so the row says nothing of it.
  Value: () => null,
  Detail,
}
