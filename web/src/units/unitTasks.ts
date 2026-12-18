// The tasks of a unit (the org screen's タスク tab, docs/protocol.md "Tickets"): the tickets of every team that runs in the unit or in a unit under it,
// read from the answer of `GET /api/orgs/<org>/tickets` that the tasks screen reads too. A unit's team is the team of the same id (`ChartUnit.team`
// is set on a unit a harness runs). Nothing is worked out here that the node or a team's runtime worked out: the order is theirs.
import type { ReasonCode } from '../api/clientApi'
import type { OrgTicketsAnswer, TeamTickets } from '../api/ticketsAnswers'

/**
 * A team of the unit whose tickets are not in the answer: with the reason the node gave, or none when the answer does not name the team at all, and the reason's code when the
 * node gave one (docs/protocol.md, "Reason codes").
 */
export interface MissingTeam {
  team: string
  reason: string | undefined
  code?: ReasonCode
}

/** What the tab draws for a unit: the answer cut to its teams, the teams of the unit that have none, and whether the unit has any team at all. */
export interface UnitTasks {
  /** The teams of the unit that answered, as they answered (the order of the unit's teams). */
  teams: readonly TeamTickets[]
  /** Every team of the unit whose tickets are not in the answer, in the unit's order: never taken for a team with nothing to do. */
  unavailable: readonly MissingTeam[]
  /** Whether a harness runs the unit or a unit under it; a unit with none has no tasks to show, which is not an empty board. */
  hasTeam: boolean
}

export function tasksOfUnit(answer: OrgTicketsAnswer, teamIds: readonly string[]): UnitTasks {
  const byTeam = new Map(answer.teams.map((team) => [team.team, team]))
  const reasons = new Map(answer.unavailable.map((one) => [one.team, one]))
  const teams: TeamTickets[] = []
  const missing: MissingTeam[] = []
  for (const id of teamIds) {
    const asked = byTeam.get(id)
    if (asked !== undefined) teams.push(asked)
    // A team that neither list names is missing all the same, with no reason invented: its tasks are not known, and not none.
    else missing.push(missingTeam(id, reasons.get(id)))
  }
  return { teams, unavailable: missing, hasTeam: teamIds.length > 0 }
}

const missingTeam = (team: string, given: OrgTicketsAnswer['unavailable'][number] | undefined): MissingTeam =>
  given === undefined ? { team, reason: undefined } : { team, reason: given.reason, ...(given.code === undefined ? {} : { code: given.code }) }

/** The same answer, with only the given teams in it, so that the screens that take a whole org's answer (`order.ts`) take a unit's. */
export const answerOfUnit = (answer: OrgTicketsAnswer, unitTasks: UnitTasks): OrgTicketsAnswer => ({
  ...answer,
  teams: unitTasks.teams,
  unavailable: unitTasks.unavailable.flatMap(({ team, reason, code }) => (reason === undefined ? [] : [{ team, reason, ...(code === undefined ? {} : { code }) }])),
})
