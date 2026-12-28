import { createContext, use, type ReactNode } from 'react'
import type { Messages } from '../i18n/en'
import { useEntryCounts, type EntryCounts } from './useEntryCounts'

const Counts = createContext<EntryCounts | undefined>(undefined)

/** The counts of the entries, read once for the main menu and for the pages that say one of them again. */
export function EntryCountsProvider({ children }: { children: ReactNode }) {
  return <Counts value={useEntryCounts()}>{children}</Counts>
}

/** The counts as they were read for the whole frame. */
export function useCountsOfEntries(): EntryCounts {
  const counts = use(Counts)
  if (counts === undefined) throw new Error('useCountsOfEntries must be used within an EntryCountsProvider')
  return counts
}

/** What waits to be approved, for the page of the settings it waits on: nothing while the count is not known, since the entry says that already. */
export function approvalsToSay({ approvals }: EntryCounts, t: Messages): { count: number; label: string } | undefined {
  return approvals.status === 'known' && approvals.count > 0 ? { count: approvals.count, label: t.notices.devicesMark(approvals.count) } : undefined
}
