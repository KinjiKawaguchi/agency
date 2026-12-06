import type { Me } from '../../../api/clientApi'
import type { TargetRequest } from './targetChanges'

/** A change of this unit's targets that waits for the root key's signature. */
export interface HeldTarget {
  id: string
  kind: 'setTarget' | 'clearTarget'
  kpi: string
  value?: string
  by?: string
}

/** The held changes of one unit's targets that `/api/me` gives its owner, oldest first: only the two kinds of a target, and only this unit's. */
export function heldTargetsOf(me: Me, org: string, unit: string): HeldTarget[] {
  const changes = me.rootChanges
  if (changes === undefined) return []
  return changes.flatMap((change): HeldTarget[] => {
    if (change.org !== org || change.unit !== unit || change.kpi === undefined) return []
    if (change.kind === 'clearTarget') return [{ id: change.id, kind: 'clearTarget', kpi: change.kpi }]
    if (change.kind !== 'setTarget') return []
    return [{ id: change.id, kind: 'setTarget', kpi: change.kpi, ...(change.value === undefined ? {} : { value: change.value }), ...(change.by === undefined ? {} : { by: change.by }) }]
  })
}

/** What the node was asked, as a held change: the line of a change the node holds, until `/api/me` has been read again and says it itself. */
export function heldTargetOfRequest(request: TargetRequest): HeldTarget {
  if (request.kind === 'clear') return { id: 'received', kind: 'clearTarget', kpi: request.input.kpi }
  return { id: 'received', kind: 'setTarget', kpi: request.input.kpi, value: request.input.value, by: request.input.by }
}
