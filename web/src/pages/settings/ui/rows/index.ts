import type { GroupId, SettingsRow } from '../../model/row'
import { accountRow } from './account'
import { browsersRow } from './browsers'
import { confirmRow } from './confirm'
import { historyRow } from './history'
import { lookRow } from './look'
import { membersRow } from './members'
import { nodeRow } from './node'
import { pluginsRow } from './plugins'
import { noticesRow } from './notices'
import { recoveryKeyRow } from './recoveryKey'
import { speedRow } from './speed'
import { voiceRow } from './voice'

/** The rows of the settings in the order the groups list them. A row is added here, and nowhere else of the screen. */
export const ROWS: readonly SettingsRow[] = [accountRow, browsersRow, confirmRow, recoveryKeyRow, nodeRow, speedRow, membersRow, historyRow, pluginsRow, noticesRow, voiceRow, lookRow]

export const GROUPS: readonly GroupId[] = ['account', 'security', 'connections', 'org', 'notices', 'input', 'look']
