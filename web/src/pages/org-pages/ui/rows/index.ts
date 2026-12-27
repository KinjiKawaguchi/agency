import type { PageRow } from '@/widgets/page-rows'
import { historyRow } from './history'
import { membersRow } from './members'
import { pluginsRow } from './plugins'
import { recoveryKeyRow } from './recoveryKey'

/** The pages of the organization after its chart, in their order. */
export const ROWS: readonly PageRow[] = [membersRow, historyRow, pluginsRow, recoveryKeyRow]
