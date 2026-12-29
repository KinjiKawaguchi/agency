import type { Kpi } from '../../../../../../../bindings/Kpi'
import type { Target } from '../../../../../../../bindings/Target'
import type { OrgChart, OrgDefinition } from '@/api/clientApi'

/** One aim of a project: the KPI the team's plan says it is meant to move, and the target the team's own unit has for it. */
export interface ProjectAim {
  /** The KPI's id, as the aim names it. */
  kpi: string
  /**
   * The KPI as the chart lists it, the one its targets were set in; for a KPI no target names, which the chart leaves out (docs/protocol.md, "The chart"), as the
   * definition lists it. Absent when neither read lists it (reads of versions apart).
   */
  known?: Kpi
  /** The target of the team's own unit for the KPI; absent when that unit has none. A unit above's target is never the project's. */
  target?: Target
}

/**
 * The aims of the project `ref` of `team`, in the order of the team's plan: those of `teams[].plan.aims[]` whose `epic` is `ref`, the same text whole. Each is linked to
 * the target the team's own unit (the unit whose id is the team's) has for the aim's KPI on the chart, by ids only (docs/protocol.md, "A unit's targets").
 */
export function projectAims(definition: Pick<OrgDefinition, 'teams' | 'kpis'>, chart: Pick<OrgChart, 'units' | 'kpis'>, team: string, ref: string): ProjectAim[] {
  const plan = definition.teams.find((one) => one.id === team)?.plan
  const aims = (plan?.aims ?? [] /* stand-in-ok(optional): a plan that states no aim leaves the field out */).filter((aim) => aim.epic === ref)
  const targets = chart.units.find((unit) => unit.id === team)?.targets
  return aims.map(({ kpi }) => {
    const known = chart.kpis?.find((one) => one.id === kpi) ?? definition.kpis?.find((one) => one.id === kpi)
    const target = targets?.find((one) => one.kpi === kpi)
    return { kpi, ...(known === undefined ? {} : { known }), ...(target === undefined ? {} : { target }) }
  })
}
