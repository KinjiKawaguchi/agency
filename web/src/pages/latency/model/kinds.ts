import type { LatencySeries, Metrics } from '@/api/metricsApi'
import { groupsOf, verdictOf, type GroupRow, type Row, type Verdict } from './latency'

/** What a client waited for, and what the node's own calls took, are held to these: the page's limits, not the node's, which has one for its in-node reads only. */
export const CLIENT_LIMIT_MS = 500
export const CALL_LIMIT_MS = 1000

export type KindId = 'reads' | 'answers' | 'web' | 'ios' | 'otherClient' | 'calls'

/** Times that are compared with one another: they are drawn on one scale, against one limit. */
export interface Kind {
  id: KindId
  /** None where nothing says how long it may take. */
  limitMs: number | undefined
  groups: readonly KindGroup[]
}

/** What a group's closed line is marked with: a time past its limit, or one nobody can tell of. */
export interface Mark {
  verdict: 'over' | 'undetermined'
  /** How many of its calls it is told of; none where it is told of the group itself. */
  calls?: number
}

export interface KindGroup extends GroupRow {
  verdict: Verdict['kind'] | undefined
  /** The group's own verdict, or that of its calls: a busy, fast call would hide a rare, slow one in the time of the group. */
  mark: Mark | undefined
  /** What its hours are worked out of. */
  series: readonly LatencySeries[]
}

const clientOf = (one: LatencySeries): KindId => (one.client === 'web' ? 'web' : one.client === 'ios' ? 'ios' : 'otherClient')

function kindOf(id: KindId, series: readonly LatencySeries[], kind: LatencySeries['kind'], limitMs: number | undefined): Kind {
  const groups = groupsOf(series, kind).map((group) => {
    const verdict = limitMs === undefined ? undefined : verdictOf(group.p95, limitMs)?.kind
    return { ...group, verdict, mark: limitMs === undefined ? undefined : markOf(verdict, group.routes, limitMs), series: series.filter((one) => one.group === group.key) }
  })
  // What is over its limit is what the page is opened for. The busiest stay first among the rest.
  return { id, limitMs, groups: [...groups.filter((one) => one.mark !== undefined), ...groups.filter((one) => one.mark === undefined)] }
}

/** Over comes before what cannot be told, and the group's own time before its calls'. */
function markOf(own: Verdict['kind'] | undefined, routes: readonly Row[], limitMs: number): Mark | undefined {
  const found = routes.map((route) => verdictOf(route.p95, limitMs)?.kind)
  for (const verdict of ['over', 'undetermined'] as const) {
    if (own === verdict) return { verdict }
    const calls = found.filter((one) => one === verdict).length
    if (calls > 0) return { verdict, calls }
  }
  return undefined
}

/**
 * The node's in-node reads stand apart from its other answers: the node's limit is for those reads alone, and an answer that waits for a team or for another node
 * would be marked over a limit it does not have. A kind nothing was measured of is left out.
 */
export function kindsOf({ series, budgetInNodeReadP95Ms }: Pick<Metrics, 'series' | 'budgetInNodeReadP95Ms'>): readonly Kind[] {
  const served = series.filter((one) => one.kind === 'serve')
  const client = (id: KindId): Kind => kindOf(id, series.filter((one) => one.kind === 'client' && clientOf(one) === id), 'client', CLIENT_LIMIT_MS)
  return [
    kindOf('reads', served.filter((one) => one.isInNodeRead), 'serve', budgetInNodeReadP95Ms),
    kindOf('answers', served.filter((one) => !one.isInNodeRead), 'serve', undefined),
    client('web'),
    client('ios'),
    client('otherClient'),
    kindOf('calls', series.filter((one) => one.kind === 'call'), 'call', CALL_LIMIT_MS),
  ].filter((kind) => kind.groups.length > 0)
}

export interface Tally {
  judged: number
  over: number
  undetermined: number
}

/** How many of the groups that have a limit are past it, themselves or by one of their calls, and how many cannot be told. */
export function tallyOf(kinds: readonly Kind[]): Tally {
  const judged = kinds.flatMap((kind) => kind.groups).filter((group) => group.verdict !== undefined)
  const marked = (verdict: Mark['verdict']): number => judged.filter((group) => group.mark?.verdict === verdict).length
  return { judged: judged.length, over: marked('over'), undetermined: marked('undetermined') }
}
