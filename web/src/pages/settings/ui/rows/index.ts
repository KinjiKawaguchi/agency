import type { GroupId, SettingsRow } from '../../model/row'
import { developerRow } from '../developer/developerRow'
import { lookRow } from '../look/lookRow'
import { noticesRow } from '../notices/noticesRow'
import { accountRow } from './account'
import { historyRow } from './history'
import { membersRow } from './members'
import { nodeRow } from '../node/nodeRow'
import { signersRow } from '../signers/signersRow'
import { pluginsRow } from './plugins'
import { recoveryKeyRow } from './recoveryKey'
import { speedRow } from './speed'

/** The rows of the settings in the order the groups list them. A row is added here, and nowhere else of the screen. */
export const ROWS: readonly SettingsRow[] = [accountRow, signersRow, recoveryKeyRow, nodeRow, speedRow, membersRow, historyRow, pluginsRow, noticesRow, lookRow, developerRow]

export const GROUPS: readonly GroupId[] = ['account', 'security', 'connections', 'org', 'notices', 'look']

/** The groups that have a heading. Over a single row it would only say the row's name again. */
export const HEADED = ['security', 'connections', 'org'] as const satisfies readonly GroupId[]
