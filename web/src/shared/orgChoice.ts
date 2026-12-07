import { useCallback, useMemo, useSyncExternalStore } from 'react'
import type { Me } from '../api/clientApi'

/**
 * The orgs the account looks at: one choice for every screen, kept in the browser for each account. None chosen is every org the account belongs to,
 * which is where a screen starts and where one step takes it back.
 */
const keyOf = (account: string): string => `agency.orgs.chosen.${account}`

const listeners = new Set<() => void>()
/** What was chosen where the browser keeps nothing (storage refused), so that the choice holds until the page is closed. */
const unstored = new Map<string, string>()

const NOBODY = 'none'

function rawOf(account: string): string | null {
  try {
    return window.localStorage.getItem(keyOf(account))
  } catch {
    const kept = unstored.get(account)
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

function write(account: string, orgs: readonly string[]): void {
  const raw = orgs.length === 0 ? null : JSON.stringify(orgs)
  try {
    if (raw === null) window.localStorage.removeItem(keyOf(account))
    else window.localStorage.setItem(keyOf(account), raw)
  } catch {
    if (raw === null) unstored.delete(account)
    else unstored.set(account, raw)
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
  /** Chooses these orgs for every screen; none chooses every org. */
  choose: (orgs: readonly string[]) => void
  /** Goes back to every org, in one step. */
  clear: () => void
}

/** The org choice of the account: `me` may be none while it is read, and the choice then names nothing. */
export function useOrgChoice(me: Me | undefined): OrgChoice {
  const account = me === undefined ? NOBODY : me.account.id
  const raw = useSyncExternalStore(subscribe, () => rawOf(account), () => null)
  const chosen = useMemo(() => (me === undefined ? [] : parseChoice(raw).filter((id) => me.orgs.some((org) => org.id === id))), [me, raw])
  const shown = useMemo(() => (me === undefined ? [] : shownOrgs(me, chosen)), [me, chosen])
  const choose = useCallback((orgs: readonly string[]) => (account === NOBODY ? undefined : write(account, orgs)), [account])
  const clear = useCallback(() => choose([]), [choose])
  return { chosen, shown, choose, clear }
}
