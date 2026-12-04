import type { Me } from '../api/clientApi'
import { isId } from './recoveries'

/** What the node says of one org's recovery key: it exists, it does not, or the node did not say (an older node, or no answer in the form expected). */
export type KeyState = 'made' | 'notMade' | 'notKnown'

export interface OrgKey {
  org: { id: string; label: string }
  state: KeyState
  /** When the version that set the current key was signed, as the node gave it; left out when the node did not say, or when there is no key. */
  madeAt?: string
}

/** The worst first: a missing key is what the owner has to act on, then one the node did not answer for, then a key that is there. */
const WORST_FIRST: readonly KeyState[] = ['notMade', 'notKnown', 'made']

/**
 * The recovery key of each org whose root key this node holds, in the node's order. Only the org's root node can say, and only to its owner, so an org this node
 * does not hold the root of is not listed. What is read is checked, not trusted: a `recoveryKey` that is not `{ isSet: boolean }` is a node that did not say.
 */
export function keysOfRootOrgs(me: Me): OrgKey[] {
  return me.orgs.flatMap((org) => {
    if (org.isRoot !== true) return []
    const said: unknown = org.recoveryKey
    const isSet = typeof said === 'object' && said !== null ? (said as Record<string, unknown>).isSet : undefined
    const madeAt = typeof said === 'object' && said !== null ? (said as Record<string, unknown>).madeAt : undefined
    const state: KeyState = typeof isSet !== 'boolean' ? 'notKnown' : isSet ? 'made' : 'notMade'
    return [{ org: { id: org.id, label: org.label }, state, ...(state === 'made' && typeof madeAt === 'string' && madeAt !== '' ? { madeAt } : {}) }]
  })
}

/** The one state the row's value says for several orgs. */
export function worstOf(keys: readonly OrgKey[]): KeyState | undefined {
  return WORST_FIRST.find((state) => keys.some((key) => key.state === state))
}

/** The command that makes the key, or replaces one that is there. An id the node would not have made is never put into a command to paste: only its name is shown. */
export const commandOf = (key: OrgKey): string => {
  if (!isId(key.org.id)) return 'agency root-recovery'
  return `agency root-recovery --org ${key.org.id}${key.state === 'made' ? ' --replace' : ''}`
}
