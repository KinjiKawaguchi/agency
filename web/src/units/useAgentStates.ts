import { useTeams } from '../api/queries'
import type { PersonState } from '../api/teamview'

/** What the teams of an org say each of its agents is doing: the org agent's id to the state of the participant the home node says it is. */
export interface AgentStates {
  states: ReadonlyMap<string, PersonState>
  /** The teams are still being read: an agent with no state yet is not one that has none. */
  isLoading: boolean
}

/**
 * The state of each agent of `org` that a team view tells. The join of a team's participant to an org agent is the node's (`agentParties`); an agent
 * with no participant in a team that was read has no state here, and one whose state the team does not know says `unknown`, which a screen does not draw.
 */
export function useAgentStates(org: string): AgentStates {
  const { teams, isLoading } = useTeams()
  const states = new Map<string, PersonState>()
  for (const team of teams) {
    if (team.view.org !== org) continue
    for (const person of team.view.people) {
      const agent = team.agentParties.get(person.id)
      if (agent !== undefined) states.set(agent, person.state)
    }
  }
  return { states, isLoading }
}
