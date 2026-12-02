import { useTeams } from '../api/queries'
import type { PersonState } from '../api/teamview'

/** What the teams of an org say each of its agents is doing: the org agent's id to the state of the participant the home node says it is. */
export interface AgentReading {
  state: PersonState
  /** When the state last changed, as the team gave it. */
  since: string | undefined
  /** The one line the team's runtime gives (for example "no next item"); empty when it gives none. */
  note: string
  /** The team runtimes' names for the agent (a view's person `id`), one for each team that has it as a participant: what events and messages call it. */
  names: readonly string[]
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
  const states = new Map<string, PersonState>()
  const readings = new Map<string, AgentReading>()
  for (const team of teams) {
    if (team.view.org !== org) continue
    for (const person of team.view.people) {
      const agent = team.agentParties.get(person.id)
      if (agent === undefined) continue
      states.set(agent, person.state)
      // stand-in-ok(optional): an agent seen for the first time has no names yet, and a name is added to the ones already there
      readings.set(agent, { state: person.state, since: person.since, note: person.status, names: [...(readings.get(agent)?.names ?? []), person.id] })
    }
  }
  return { states, readings, isLoading }
}
