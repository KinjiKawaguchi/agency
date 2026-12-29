import { useState } from 'react'
import type { PluginRead } from '../../plugins/usePluginRead'

/**
 * Whether the node has said that the unit keeps to no plugin's rules. What it said stands while a later read fails, so that an outage does not take away the start of a unit with no
 * target with what is typed in it. Before it has said, and when the unit's plugins were never read, the answer is no.
 */
export function useIsRuleless(unit: string, status: PluginRead<unknown>['status'], rules: number): boolean {
  const [ruleless, setRuleless] = useState<string>()
  const said = status === 'available' ? rules === 0 : status === 'none' ? true : undefined
  // The unit last said to keep to none, forgotten once the node says that it keeps to some.
  if (said === true && ruleless !== unit) setRuleless(unit)
  if (said === false && ruleless === unit) setRuleless(undefined)
  return said ?? (status === 'unknown' && ruleless === unit)
}
