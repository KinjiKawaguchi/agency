import type { OrgStates } from '@/entities/team/@x/presence'
import { teamKey, type Team } from '@/api/teams'
import type { PersonState, PersonStatus, TeamRequest } from '@/api/teamview'
import { presenceOf, type Presence } from '@/entities/person/@x/presence'
import type { AgentReading } from './useAgentStates'

/** A member as one team lists them: the participant, and what they need from the viewer there. */
export interface MemberInTeam {
  team: Team
  person: PersonStatus
  presence: Presence
}

/**
 * The participants the teams of the org name as this member (`names`: the team's key to the runtime's name for them), in the teams that have been read: a team that has not
 * answered says nothing of them, and one that does not list the name has no participant for them.
 */
export function membershipsOf(states: OrgStates | undefined, names: ReadonlyMap<string, string>): MemberInTeam[] {
  if (states === undefined) return []
  const teams = states.teams.flatMap(({ state }) => (state.status === 'ready' ? [state.team] : []))
  return teams.flatMap((team) => {
    const person = team.view.people.find((one) => one.id === names.get(teamKey(team)))
    return person === undefined ? [] : [{ team, person, presence: presenceOf(person, team.waitingOnViewer) }]
  })
}

/** What a member needs of the viewer, if anything: the viewer's answer, in any team, before waiting on someone else. Working, idle and away are the state, which the page gives as it does. */
export function urgentPresence(memberships: readonly MemberInTeam[]): 'needs-you' | 'waiting' | undefined {
  if (memberships.some((one) => one.presence === 'needs-you')) return 'needs-you'
  return memberships.some((one) => one.presence === 'waiting') ? 'waiting' : undefined
}

/** The requests that hold the member up, in the teams where they wait for the viewer's answer: what the viewer is asked. */
export function awaitedBy(memberships: readonly MemberInTeam[]): Array<{ team: Team; request: TeamRequest }> {
  return memberships
    .filter((one) => one.presence === 'needs-you')
    .flatMap(({ team, person }) => team.view.requests.filter((request) => request.blocks.includes(person.id)).map((request) => ({ team, request })))
}

/** What the page says of a member beside their kind: the viewer's turn or waiting on someone else when that is so, else the state the team gives and the time it changed, when the state is known. */
export type HeadState = { word: 'needs-you' | 'waiting' | Exclude<PersonState, 'unknown'>; since: string | undefined }

export function headStateOf(urgent: 'needs-you' | 'waiting' | undefined, reading: Pick<AgentReading, 'state' | 'since'> | undefined): HeadState | undefined {
  const known = reading !== undefined && reading.state !== 'unknown' ? { state: reading.state, since: reading.since } : undefined
  // The time a state changed is not the time a member began to wait, so the viewer's turn and waiting have none.
  if (urgent !== undefined) return { word: urgent, since: undefined }
  return known === undefined ? undefined : { word: known.state, since: known.since }
}
