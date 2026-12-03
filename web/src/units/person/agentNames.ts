import type { OrgStates } from '../../api/queries'
import { readAgents } from '../useAgentStates'

/**
 * What the teams of an org say of how they name one agent: still being read (a team of the org has not answered, so the agent may be named there), or known, with the names
 * the teams that were read give and the teams whose view could not be read, which may name the agent too.
 */
export type AgentNames = { status: 'loading' } | { status: 'known'; names: ReadonlyMap<string, string>; unread: readonly string[] }

/** Only the teams of this org count. An org the viewer has no teams in names nobody; an agent no read team names has no names, which is not the same as no team naming it while one is unread. */
export function namesOfAgent(states: OrgStates | undefined, agent: string): AgentNames {
  if (states === undefined) return { status: 'known', names: new Map(), unread: [] }
  const { teams } = states
  if (teams.some(({ state }) => state.status === 'loading')) return { status: 'loading' }
  const read = teams.flatMap(({ state }) => (state.status === 'ready' ? [state.team] : []))
  const reading = readAgents(read, states.org.id).get(agent)
  return {
    status: 'known',
    names: reading === undefined ? new Map() : reading.teamNames,
    unread: teams.flatMap(({ ref, state }) => (state.status === 'failed' ? [ref.label] : [])),
  }
}
