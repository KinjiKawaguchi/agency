import type { ChartUnit, OrgChart } from './clientApi'

/** The units from the top of the chart down to this one, itself last. Nothing where the chart does not have it, or does not lead from it to a top. */
export function wayTo(chart: Pick<OrgChart, 'units'>, unit: string): readonly ChartUnit[] | undefined {
  const units = new Map(chart.units.map((one) => [one.id, one]))
  const climb = (id: string, below: readonly ChartUnit[]): readonly ChartUnit[] | undefined => {
    const here = units.get(id)
    if (here === undefined || below.includes(here)) return undefined
    const way = [here, ...below]
    return here.parent === undefined ? way : climb(here.parent, way)
  }
  return climb(unit, [])
}

/** The units above a team, from the top of the chart down. Nothing where its way is not known. */
export const unitsAbove = (chart: Pick<OrgChart, 'units'>, team: string): ReadonlyArray<Pick<ChartUnit, 'id' | 'label'>> | undefined => wayTo(chart, team)?.slice(0, -1).map(({ id, label }) => ({ id, label }))

/** The units a member of the chart heads without sitting in them, by name; none for one the chart does not have. */
export function alsoHeads(chart: Pick<OrgChart, 'units' | 'members'>, member: string, team: string): readonly string[] {
  const found = chart.members.find((one) => one.id === member)
  if (found === undefined) return []
  return chart.units.filter((unit) => found.heads.includes(unit.id) && unit.id !== team && unit.id !== found.unit).map((unit) => unit.label)
}
