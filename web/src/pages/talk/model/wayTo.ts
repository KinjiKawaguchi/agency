import type { OrgChart } from '@/api/clientApi'
import type { Unit } from '@/features/conversation-list'

/** The units above a team, from the top of the chart down. Nothing where the chart does not have the team, or does not lead from it to a top. */
export function unitsAbove(chart: Pick<OrgChart, 'units'>, team: string): readonly Unit[] | undefined {
  const units = new Map(chart.units.map((unit) => [unit.id, unit]))
  const climb = (id: string, below: readonly string[], found: readonly Unit[]): readonly Unit[] | undefined => {
    const unit = units.get(id)
    if (unit === undefined || below.includes(id)) return undefined
    const above = below.length === 0 ? found : [{ id: unit.id, label: unit.label }, ...found]
    return unit.parent === undefined ? above : climb(unit.parent, [...below, id], above)
  }
  return climb(team, [], [])
}

/** The units a member of the chart heads without sitting in them, by name; none for one the chart does not have. */
export function alsoHeads(chart: Pick<OrgChart, 'units' | 'members'>, member: string, team: string): readonly string[] {
  const found = chart.members.find((one) => one.id === member)
  if (found === undefined) return []
  return chart.units.filter((unit) => found.heads.includes(unit.id) && unit.id !== team && unit.id !== found.unit).map((unit) => unit.label)
}
