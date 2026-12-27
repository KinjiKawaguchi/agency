import type { OrgStates } from '../../teams/useTeams'
import { waitingPerTeam } from '@/entities/request'

/**
 * What the owner's page can say of the requests that wait for them in one org: still being read (a team of this org has not answered), or known, with the count of each
 * team that was read and the teams that could not be, so that a count is never given as the whole when a team could not be read.
 */
export type WaitingInOrg = { status: 'loading' } | { status: 'known'; perTeam: ReadonlyArray<{ team: string; count: number }>; unread: readonly string[] }

/** Only the teams of this org count: another org's team that is slow or fails says nothing of this one. An org the viewer has no teams in has nothing waiting. */
export function waitingInOrg(states: OrgStates | undefined): WaitingInOrg {
  if (states === undefined) return { status: 'known', perTeam: [], unread: [] }
  const { teams } = states
  if (teams.some(({ state }) => state.status === 'loading')) return { status: 'loading' }
  const read = teams.flatMap(({ state }) => (state.status === 'ready' ? [state.team] : []))
  return {
    status: 'known',
    perTeam: waitingPerTeam(read, states.org.id).map(({ team, count }) => ({ team: team.view.label, count })),
    unread: teams.flatMap(({ ref, state }) => (state.status === 'failed' ? [ref.label] : [])),
  }
}

/** The same for the org with this id among the orgs the account has. */
export const waitingInOrgOf = (orgs: readonly OrgStates[], id: string): WaitingInOrg => waitingInOrg(orgs.find((one) => one.org.id === id))
