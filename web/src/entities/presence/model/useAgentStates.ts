import { useTeams } from '@/entities/team/@x/presence'
import { teamKey, type Team } from '@/api/teams'
import type { PersonState } from '@/api/teamview'

/** What the teams of an org say each of its agents is doing: the org agent's id to the state of the participant the home node says it is. */
export interface AgentReading {
  state: PersonState
  /** When the state last changed, as the team gave it. */
  since: string | undefined
  /** The one line the team's runtime gives (for example "no next item"); empty when it gives none. */
  note: string
  /**
   * The name each team's runtime has for the agent (a view's person `id`), by team (`org/team`): what that team's events and messages call it. A name is
   * only the agent's within the team that gives it, since another team may call someone else by the same name.
   */
  teamNames: ReadonlyMap<string, string>
}

export interface AgentStates {
  states: ReadonlyMap<string, PersonState>
  /** The teams are still being read: an agent with no state yet is not one that has none. */
  isLoading: boolean
}

/**
 * The state of each agent of `org` that a team view tells. The join of a team's participant to an org agent is the node's (`agentParties`); an agent
 * with no participant in a team that was read has no state here, and one whose state the team does not know says `unknown`, which a screen does not draw.
 */
export function useAgentStates(org: string): AgentStates & { readings: ReadonlyMap<string, AgentReading> } {
  const { teams, isLoading } = useTeams()
  const readings = readAgents(teams, org)
  return { states: new Map([...readings].map(([agent, reading]) => [agent, reading.state])), readings, isLoading }
}

/** What the given teams (read ones) say of each agent of `org`: the node's join of a team's participant to an org agent is `agentParties`, and a team another org owns says nothing. */
export function readAgents(teams: readonly Team[], org: string): ReadonlyMap<string, AgentReading> {
  const readings = new Map<string, AgentReading>()
  for (const team of teams) {
    if (team.view.org !== org) continue
    for (const person of team.view.people) {
      const agent = team.agentParties.get(person.id)
      if (agent === undefined) continue
      // stand-in-ok(optional): an agent seen for the first time has no names yet, and the name of this team is added to the ones already there
      const teamNames = new Map([...(readings.get(agent)?.teamNames ?? []), [teamKey(team), person.id]])
      readings.set(agent, { state: person.state, since: person.since, note: person.status, teamNames })
    }
  }
  return readings
}
