import type { PageRow } from '@/widgets/page-rows'
import { approvalsRow } from './approvals'
import { historyRow } from './history'
import { membersRow } from './members'
import { pluginsRow } from './plugins'
import { recoveryKeyRow } from './recoveryKey'

/** The pages of the organization after its chart, in their order. */
export const ROWS: readonly PageRow[] = [membersRow, approvalsRow, historyRow, pluginsRow, recoveryKeyRow]

/** The row an address opens: the approvals are gone once no one waits, and what became of the people who did is on the members page. */
export const rowOf = (selected: unknown, isOffered: (row: PageRow) => boolean): PageRow | undefined => {
  const named = ROWS.find((row) => row.id === selected)
  return named === approvalsRow && !isOffered(named) ? membersRow : named
}
