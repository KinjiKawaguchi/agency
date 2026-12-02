import type { OrgChart } from '../api/clientApi'
import { treeOf } from './unitModel'

/** A team of the org, which a unit that a harness runs is: its id is the unit's id (the same join as `orgchart/mine.ts`). */
export interface UnitTeam {
  org: string
  team: string
  label: string
}

/**
 * The teams of a unit and of every unit under it, the unit's own first: the ones whose tasks, state and events the unit's page tells. A unit that no harness
 * runs is not a team, and a loop in the chart is walked once.
 */
export function teamsUnder(chart: OrgChart, unit: string): UnitTeam[] {
  const tree = treeOf(chart)
  const teams: UnitTeam[] = []
  const seen = new Set<string>()
  const walk = (id: string): void => {
    if (seen.has(id)) return
    seen.add(id)
    const found = tree.units.get(id)
    if (found === undefined) return
    if (found.team !== undefined) teams.push({ org: chart.org, team: found.id, label: found.label })
    for (const child of tree.childrenOf(id)) walk(child)
  }
  walk(unit)
  return teams
}

/** The ids of a unit and of every unit under it, the unit first. */
export function unitsUnder(chart: OrgChart, unit: string): string[] {
  const tree = treeOf(chart)
  const found: string[] = []
  const seen = new Set<string>()
  const walk = (id: string): void => {
    if (seen.has(id) || !tree.units.has(id)) return
    seen.add(id)
    found.push(id)
    for (const child of tree.childrenOf(id)) walk(child)
  }
  walk(unit)
  return found
}

/** The agents that sit in a unit or in a unit under it, in the order of the chart. */
export function agentsUnder(chart: OrgChart, unit: string): OrgChart['members'] {
  const inside = new Set(unitsUnder(chart, unit))
  return chart.members.filter((member) => member.kind === 'agent' && member.unit !== undefined && inside.has(member.unit))
}
