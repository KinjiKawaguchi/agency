import type { Custody } from '../api/clientApi'
import type { ShownAgent } from '../api/conversationAnswers'

/** What the composer says, before anything is typed, of whether the team's node takes a message from this device. */
export type CustodyNote =
  | { kind: 'off' }
  | { kind: 'takes'; takes: readonly Custody[]; own: Custody }
  | { kind: 'generic'; own: 'file' | 'browser' }

/**
 * `agent` is the list's entry of the agent the owner writes to, and nothing while the list has not been read or does not have it; `own` is where this device's key is
 * kept as the org lists it, and nothing while that is not known. A node that names the custodies it takes is believed; without its word, a key that is not in hardware
 * gets the general note, since most teams take only hardware.
 */
export function custodyNote(agent: ShownAgent | undefined, own: Custody | undefined): CustodyNote | undefined {
  if (own === undefined) return undefined
  if (agent === undefined) return own === 'hardware' ? undefined : { kind: 'generic', own }
  if (agent.takesCustody.length === 0) return { kind: 'off' }
  return agent.takesCustody.includes(own) ? undefined : { kind: 'takes', takes: agent.takesCustody, own }
}
