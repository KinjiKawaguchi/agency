import type { NodeConvergenceEntry, OrgConvergence } from '@/api/clientApi'

/** Since when the first of them is behind. */
export const BEHIND_SINCE = '2026-12-06T08:00:00Z'

const at = (origin: string, label: string) => ({ node: { origin, label }, isHome: false })

/** A node that holds change 4 of 5, and is late. */
export const late = (n: number, since: string | undefined = BEHIND_SINCE): NodeConvergenceEntry => ({ ...at(`https://n${n}.example`, `Node ${n}`), state: 'read', version: 4, isLate: true, ...(since === undefined ? {} : { behindSince: since }), teams: [] })
/** A late node of a home node that does not say since when. */
export const lateNoTime = (n: number): NodeConvergenceEntry => ({ ...at(`https://n${n}.example`, `Node ${n}`), state: 'read', version: 4, isLate: true, teams: [] })
export const upToDate: NodeConvergenceEntry = { ...at('https://home.example', 'Home node'), isHome: true, state: 'read', version: 5, isLate: false, teams: [] }
/** One that holds an older change, for less time than the home node allows. */
export const justBehind: NodeConvergenceEntry = { ...at('https://soon.example', 'Soon node'), state: 'read', version: 4, isLate: false, behindSince: BEHIND_SINCE, teams: [] }
export const unreadable: NodeConvergenceEntry = { ...at('https://gone.example', 'Gone node'), state: 'unreachable', reason: 'This node could not get an answer from the node.', code: 'couldNotReach' }
export const notOffered: NodeConvergenceEntry = { ...at('https://old.example', 'Old node'), state: 'notOffered', release: '0.15.0' }

export const manyLate = (count: number): NodeConvergenceEntry[] => Array.from({ length: count }, (_, index) => late(index + 1))

/** What the home node answers for an org with these nodes beside its own. */
export const convergenceWith = (nodes: readonly NodeConvergenceEntry[], org = 'acme'): OrgConvergence => ({ org, newest: { version: 5, since: BEHIND_SINCE }, nodes: [upToDate, ...nodes] })
