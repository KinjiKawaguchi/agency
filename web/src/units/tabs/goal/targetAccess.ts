import type { Kpi } from '../../../../../bindings/Kpi'
import type { Target } from '../../../../../bindings/Target'
import type { Me } from '../../../api/clientApi'
import { ApiError } from '../../../api/errors'
import { POLL_MS } from '../../../api/queries'
import type { Reading } from '../../../reading/reading'
import { heldTargetsOf, type HeldTarget } from './heldTargets'

/** An answer that says the viewer is not the one to ask: the same at every read. */
export const isRefused = (error: unknown): boolean => error instanceof ApiError && (error.status === 403 || error.status === 404)

/** How the identity is read for the offer: once more only while it is answered; an identity the node refuses is not asked again, and is not retried. */
export const IDENTITY_READ = {
  retry: false as const,
  refetchInterval: (query: { state: { error: unknown } }): number | false => (isRefused(query.state.error) ? false : POLL_MS),
}

/** Only an answered owner identity on this org's root node is offered a change of a target. */
export const isOwnerOfRoot = (me: Me, org: string): boolean => me.guest === undefined && me.orgs.some((one) => one.id === org && one.isRoot === true)

/** The KPIs of the definition that a target can be set for: not those the unit has a target for (they have Edit) or has a change held for. */
export const choicesOf = (kpis: readonly Kpi[], own: readonly Target[] | undefined, held: readonly HeldTarget[]): Kpi[] =>
  kpis.filter((kpi) => own?.some((target) => target.kpi === kpi.id) !== true && !held.some((one) => one.kpi === kpi.id))

/** What waits: what the node says, and the change just asked for until the node lists a change of that KPI itself, which it does once it has been read again. */
export const heldNow = (fromNode: readonly HeldTarget[], receipt: HeldTarget | undefined): readonly HeldTarget[] =>
  receipt === undefined || fromNode.some((one) => one.kpi === receipt.kpi) ? fromNode : [...fromNode, receipt]

/** The chart is read once when a change stops waiting (signed, rejected or lapsed), and at no other time. */
export const shouldReadChart = (wasWaiting: boolean, isWaiting: boolean): boolean => wasWaiting && !isWaiting

/** The changes of a unit's targets that the node holds, from the reading of the identity: none while it is not read, and none from a read that failed. */
export const heldFrom = (me: Reading<Me>, org: string, unit: string): HeldTarget[] => (me.status === 'complete' ? heldTargetsOf(me.value, org, unit) : [])

/** A KPI by its id: the chart's list first, then the definition's; each may not be there. */
export const findKpi = (id: string, chartKpis: readonly Kpi[] | undefined, definitionKpis: readonly Kpi[] | undefined): Kpi | undefined =>
  chartKpis?.find((kpi) => kpi.id === id) ?? definitionKpis?.find((kpi) => kpi.id === id)
