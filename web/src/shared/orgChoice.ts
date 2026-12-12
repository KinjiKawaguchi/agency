import { useCallback, useMemo, useSyncExternalStore } from 'react'
import type { Me } from '../api/clientApi'

/** The screens that remember which orgs the account looks at: each keeps a choice of its own, so that narrowing one does not narrow another. */
export type OrgScreen = 'inbox' | 'talk' | 'history' | 'members' | 'org'

/**
 * The orgs the account looks at on a screen: one choice for each screen, kept in the browser for each account. None chosen is every org the account belongs to,
 * which is where a screen starts and where one step takes it back.
 */
const keyOf = (account: string, screen: OrgScreen): string => `agency.orgs.chosen.${account}.${screen}`

const listeners = new Set<() => void>()
/** What was chosen where the browser keeps nothing (storage refused), so that the choice holds until the page is closed. */
const unstored = new Map<string, string>()

const NOBODY = 'none'

function rawOf(account: string, screen: OrgScreen): string | null {
  try {
    return window.localStorage.getItem(keyOf(account, screen))
  } catch {
    const kept = unstored.get(keyOf(account, screen))
    return kept === undefined ? null : kept
  }
}

/** The org ids a stored choice names; a value that is not a list of ids chooses nothing. */
export function parseChoice(raw: string | null): readonly string[] {
  if (raw === null) return []
  try {
    const value: unknown = JSON.parse(raw)
    return Array.isArray(value) ? value.filter((one): one is string => typeof one === 'string') : []
  } catch {
    return []
  }
}

/** The orgs of the account that the choice names: an org the account has left is not chosen, and nothing chosen is every org. */
export function shownOrgs(me: Pick<Me, 'orgs'>, chosen: readonly string[]): readonly string[] {
  const own = me.orgs.map((org) => org.id)
  const kept = own.filter((id) => chosen.includes(id))
  return kept.length === 0 ? own : kept
}

function write(account: string, screen: OrgScreen, orgs: readonly string[]): void {
  const key = keyOf(account, screen)
  const raw = orgs.length === 0 ? null : JSON.stringify(orgs)
  try {
    if (raw === null) window.localStorage.removeItem(key)
    else window.localStorage.setItem(key, raw)
  } catch {
    if (raw === null) unstored.delete(key)
    else unstored.set(key, raw)
  }
  for (const listener of listeners) listener()
}

const subscribe = (listener: () => void): (() => void) => {
  listeners.add(listener)
  window.addEventListener('storage', listener)
  return () => {
    listeners.delete(listener)
    window.removeEventListener('storage', listener)
  }
}

export interface OrgChoice {
  /** The orgs chosen and still the account's; none means every org. */
  chosen: readonly string[]
  /** The orgs a screen shows: the chosen ones, or every org when none is chosen. */
  shown: readonly string[]
  /** Chooses these orgs for this screen; none chooses every org. */
  choose: (orgs: readonly string[]) => void
  /** Goes back to every org, in one step. */
  clear: () => void
}

/** The org choice of the account on a screen: `me` may be none while it is read, and the choice then names nothing. */
export function useOrgChoice(me: Me | undefined, screen: OrgScreen): OrgChoice {
  const account = me === undefined ? NOBODY : me.account.id
  const raw = useSyncExternalStore(subscribe, () => rawOf(account, screen), () => null)
  const chosen = useMemo(() => (me === undefined ? [] : parseChoice(raw).filter((id) => me.orgs.some((org) => org.id === id))), [me, raw])
  const shown = useMemo(() => (me === undefined ? [] : shownOrgs(me, chosen)), [me, chosen])
  const choose = useCallback((orgs: readonly string[]) => (account === NOBODY ? undefined : write(account, screen, orgs)), [account, screen])
  const clear = useCallback(() => choose([]), [choose])
  return { chosen, shown, choose, clear }
}
