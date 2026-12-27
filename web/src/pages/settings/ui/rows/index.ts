import type { SettingsRow } from '../../model/row'
import { developerRow } from '../developer/developerRow'
import { lookRow } from '../look/lookRow'
import { nodeRow } from '../node/nodeRow'
import { noticesRow } from '../notices/noticesRow'
import { signersRow } from '../signers/signersRow'

/** The pages of the settings, in their order. A page is added here, and nowhere else of the screen. */
export const ROWS: readonly SettingsRow[] = [lookRow, noticesRow, signersRow, nodeRow, developerRow]

/**
 * The page that is open: the one the address names, or the first where it names none that the viewer has. None while the address names a page that only some viewers have and the node has not
 * said who this one is: the first page would open and go again.
 */
export function openRowOf(rows: readonly SettingsRow[], selected: string | undefined, isKnown: boolean): SettingsRow | undefined {
  const requested = rows.find((row) => row.id === selected)
  if (requested !== undefined) return requested
  return !isKnown && ROWS.some((row) => row.id === selected) ? undefined : rows[0]
}
