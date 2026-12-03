import type { OrgStates } from '../../api/queries'
import type { Team } from '../../api/teams'
import { readAgents, type AgentReading } from '../useAgentStates'
import { readPersons } from '../usePersonStates'

/**
 * What the teams of an org say of how they name one agent: still being read (a team of the org has not answered, so the agent may be named there), or known, with the names
 * the teams that were read give and the teams whose view could not be read, which may name the agent too.
 */
export type AgentNames = { status: 'loading' } | { status: 'known'; names: ReadonlyMap<string, string>; unread: readonly string[] }

type Reader = (teams: readonly Team[], org: string) => ReadonlyMap<string, AgentReading>

/** Only the teams of this org count. An org the viewer has no teams in names nobody; a member no read team names has no names, which is not the same as no team naming them while one is unread. */
function namesOf(states: OrgStates | undefined, member: string, read: Reader): AgentNames {
  if (states === undefined) return { status: 'known', names: new Map(), unread: [] }
  const { teams } = states
  if (teams.some(({ state }) => state.status === 'loading')) return { status: 'loading' }
  const readTeams = teams.flatMap(({ state }) => (state.status === 'ready' ? [state.team] : []))
  const reading = read(readTeams, states.org.id).get(member)
  return {
    status: 'known',
    names: reading === undefined ? new Map() : reading.teamNames,
    unread: teams.flatMap(({ ref, state }) => (state.status === 'failed' ? [ref.label] : [])),
  }
}

export const namesOfAgent = (states: OrgStates | undefined, agent: string): AgentNames => namesOf(states, agent, readAgents)

/** How the teams name a person: the participants the node says are them (`personParties`). */
export const namesOfPerson = (states: OrgStates | undefined, person: string): AgentNames => namesOf(states, person, readPersons)

/** How the team whose view says what a member is doing stands: not asked for (the member is in no team, or the team is not one the viewer reads), still being read, read, or not readable. */
export type MemberTeam = 'none' | 'loading' | 'ready' | 'failed'

export function memberTeamOf(states: OrgStates | undefined, team: string | undefined): MemberTeam {
  const found = team === undefined ? undefined : states?.teams.find(({ ref }) => ref.id === team)
  return found === undefined ? 'none' : found.state.status === 'loading' ? 'loading' : found.state.status === 'failed' ? 'failed' : 'ready'
}
