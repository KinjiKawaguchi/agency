import { createContext, Suspense, use, useState, type ReactNode } from 'react'
import type { Messages } from '../i18n/en'
import type { NavCount } from '../shared/lib/navCount'
import { useEntryCounts, type ReadCounts } from './useEntryCounts'
import { JoinCount } from '../pages/org-pages'

export interface EntryCounts extends ReadCounts {
  /** The people who wait to join an org of the viewer's: the count of the organization. */
  joins: NavCount
}

const Counts = createContext<EntryCounts | undefined>(undefined)

/** The counts of the entries, read once for the main menu and for the pages that say one of them again. */
export function EntryCountsProvider({ children }: { children: ReactNode }) {
  const counts = useEntryCounts()
  const [joins, setJoins] = useState<NavCount>({ status: 'loading' })
  return (
    <Counts value={{ ...counts, joins }}>
      {children}
      <Suspense fallback={null}>
        <JoinCount onCount={setJoins} />
      </Suspense>
    </Counts>
  )
}

/** The counts as they were read for the whole frame. */
export function useCountsOfEntries(): EntryCounts {
  const counts = use(Counts)
  if (counts === undefined) throw new Error('useCountsOfEntries must be used within an EntryCountsProvider')
  return counts
}

/** What waits to be approved, for the page of the settings it waits on: nothing while the count is not known, since the entry says that already. */
export function approvalsToSay({ approvals }: EntryCounts, t: Messages): { count: number; label: string } | undefined {
  return approvals.status === 'known' && approvals.count > 0 ? { count: approvals.count, label: t.menuCounts.devicesMark(approvals.count) } : undefined
}
