import type { OrgChart } from '@/api/clientApi'

/** The names of the units above a team, from the top of the chart down. Nothing where the chart does not have the team, or does not lead from it to a top. */
export function unitsAbove(chart: Pick<OrgChart, 'units'>, team: string): readonly string[] | undefined {
  const units = new Map(chart.units.map((unit) => [unit.id, unit]))
  const climb = (id: string, below: readonly string[], names: readonly string[]): readonly string[] | undefined => {
    const unit = units.get(id)
    if (unit === undefined || below.includes(id)) return undefined
    const above = below.length === 0 ? names : [unit.label, ...names]
    return unit.parent === undefined ? above : climb(unit.parent, [...below, id], above)
  }
  return climb(team, [], [])
}
