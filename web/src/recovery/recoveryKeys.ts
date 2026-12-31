import type { Me } from '../api/clientApi'
import { isId } from '../shared/idForm'

/** What the node says of one org's recovery key: it exists, it does not, or the node did not say (an older node, or no answer in the form expected). */
export type KeyState = 'made' | 'notMade' | 'notKnown'

export interface OrgKey {
  org: { id: string; label: string }
  state: KeyState
  /** When the version that set the current key was signed, as the node gave it; left out when the node did not say, or when there is no key. */
  madeAt?: string
}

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

/** The day a key was made, in the viewer's time zone. The year is said where it is not this one. */
export function dayMade(iso: string, locale: string, now: Date): string {
  const made = new Date(iso)
  const year = made.getFullYear() === now.getFullYear() ? {} : ({ year: 'numeric' } as const)
  return new Intl.DateTimeFormat(locale, { ...year, month: 'short', day: 'numeric' }).format(made)
}

/** The command that makes the key, or replaces one that is there. An id the node would not have made is never put into a command to paste: only its name is shown. */
export const commandOf = (key: OrgKey): string => {
  if (!isId(key.org.id)) return 'agency root-recovery'
  return `agency root-recovery --org ${key.org.id}${key.state === 'made' ? ' --replace' : ''}`
}

/** The command that ends the change of a key once its wait is over, by the same rule. */
export const finishCommandOf = (key: OrgKey): string => (isId(key.org.id) ? `agency root-recover --org ${key.org.id} --finish` : 'agency root-recover')
