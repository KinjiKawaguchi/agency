import type { Kpi } from '../../../../../../../bindings/Kpi'
import type { Target } from '../../../../../../../bindings/Target'
import type { ChartUnit, OrgChart } from '@/api/clientApi'
import { unitsUnder } from '../../../model/subtree'

/** What one KPI is to a unit: the unit's own target for it, and the nearest target for it among the units above, which is a reference and never the unit's own. */
export interface Goal {
  kpi: Kpi
  own?: Target
  above?: { unit: ChartUnit; target: Target }
}

const targetFor = (unit: ChartUnit, kpi: string): Target | undefined => unit.targets?.find((target) => target.kpi === kpi)

/** The units above one, nearest first. */
function unitsAbove(chart: OrgChart, unit: ChartUnit): ChartUnit[] {
  const above: ChartUnit[] = []
  for (let at = unit.parent; at !== undefined; ) {
    const parent = chart.units.find((one) => one.id === at)
    if (parent === undefined) break
    above.push(parent)
    at = parent.parent
  }
  return above
}

/**
 * The KPIs that this unit or a unit above it has a target for, in the order the definition lists the KPIs. A KPI that only a unit above has a target for is
 * listed with no target of its own: a unit does not inherit one.
 */
export function goalsOf(chart: OrgChart, unitId: string): Goal[] {
  const unit = chart.units.find((one) => one.id === unitId)
  if (unit === undefined) return []
  const above = unitsAbove(chart, unit)
  return (chart.kpis ?? [] /* stand-in-ok(optional): a chart with no target lists no KPI, so a unit has no goal to draw */).flatMap((kpi) => {
    const own = targetFor(unit, kpi.id)
    const nearest = above.flatMap((one) => {
      const target = targetFor(one, kpi.id)
      return target === undefined ? [] : [{ unit: one, target }]
    })[0]
    return own === undefined && nearest === undefined ? [] : [{ kpi, ...(own === undefined ? {} : { own }), ...(nearest === undefined ? {} : { above: nearest }) }]
  })
}

/** The targets a unit under another has of its own, with the KPI each is for, and the unit right above it. */
export interface UnitTargets {
  unit: ChartUnit
  above?: ChartUnit
  targets: Array<{ kpi: Kpi; target: Target }>
}

/** The units under one that have targets of their own, in the order of the tree. A target for a KPI that the chart does not list has no unit to be written in and is left out. */
export function targetsBelow(chart: OrgChart, unitId: string): UnitTargets[] {
  const units = new Map(chart.units.map((one) => [one.id, one]))
  return unitsUnder(chart, unitId).slice(1).flatMap((id) => {
    const unit = units.get(id)
    if (unit === undefined) return []
    const targets = (chart.kpis ?? [] /* stand-in-ok(optional): a chart with no target lists no KPI, so no unit has a target to draw */).flatMap((kpi) => {
      const target = targetFor(unit, kpi.id)
      return target === undefined ? [] : [{ kpi, target }]
    })
    const above = unit.parent === undefined ? undefined : units.get(unit.parent)
    return targets.length === 0 ? [] : [{ unit, targets, ...(above === undefined ? {} : { above }) }]
  })
}
