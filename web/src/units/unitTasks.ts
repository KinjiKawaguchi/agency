// The tasks of a unit (the org screen's タスク tab, docs/protocol.md "Tickets"): the tickets of every team that runs in the unit or in a unit under it,
// read from the answer of `GET /api/orgs/<org>/tickets` that the tasks screen reads too. A unit's team is the team of the same id (`ChartUnit.team`
// is set on a unit a harness runs). Nothing is worked out here that the node or a team's runtime worked out: the order is theirs.
import type { OrgTicketsAnswer, TeamTickets } from '../api/ticketsAnswers'
import type { UnitTree } from './unitModel'

/** The ids of the teams that run in `unit` and in every unit under it, in the order the definition gives the units (the unit first, then its children, deep first). */
export function teamsOfUnit(tree: UnitTree, unit: string): readonly string[] {
  const teams: string[] = []
  const seen = new Set<string>()
  const walk = (id: string): void => {
    // A unit is walked once: a cycle in a chart that is not well formed does not loop.
    if (seen.has(id)) return
    seen.add(id)
    if (tree.units.get(id)?.team !== undefined) teams.push(id)
    for (const child of tree.childrenOf(id)) walk(child)
  }
  walk(unit)
  return teams
}

/** What the tab draws for a unit: the answer cut to its teams, the teams of the unit that have none, and whether the unit has any team at all. */
export interface UnitTasks {
  /** The teams of the unit that answered, as they answered (the order of the unit's teams). */
  teams: readonly TeamTickets[]
  /** The teams of the unit whose tickets are not in the answer, each with the reason the node gave: never taken for a team with nothing to do. */
  unavailable: ReadonlyArray<{ team: string; reason: string }>
  /** Whether a harness runs the unit or a unit under it; a unit with none has no tasks to show, which is not an empty board. */
  hasTeam: boolean
}

export function tasksOfUnit(answer: OrgTicketsAnswer, teamIds: readonly string[]): UnitTasks {
  const byTeam = new Map(answer.teams.map((team) => [team.team, team]))
  const unavailable = new Map(answer.unavailable.map((one) => [one.team, one.reason]))
  const teams: TeamTickets[] = []
  const missing: Array<{ team: string; reason: string }> = []
  for (const id of teamIds) {
    const asked = byTeam.get(id)
    // A team of the unit that the answer names neither way is left out: no reason is invented for it.
    const reason = unavailable.get(id)
    if (asked !== undefined) teams.push(asked)
    else if (reason !== undefined) missing.push({ team: id, reason })
  }
  return { teams, unavailable: missing, hasTeam: teamIds.length > 0 }
}

/** The same answer, with only the given teams in it, so that the screens that take a whole org's answer (`order.ts`) take a unit's. */
export const answerOfUnit = (answer: OrgTicketsAnswer, unitTasks: UnitTasks): OrgTicketsAnswer => ({ ...answer, teams: unitTasks.teams, unavailable: unitTasks.unavailable })
