import type { SnapshotSource } from '@/api/clientApi'
import type { TeamState } from '@/api/queries'
import type { OrgStates } from '@/teams/useTeams'
import type { Team } from '@/api/teams'
import type { WorkItem } from '@/api/teamview'
import { blockedWork } from '../../model/epics'
import type { UnitTeam } from '../../model/subtree'

interface Place {
  org: string
  team: string
  /** The unit's name for the team. */
  label: string
}

export interface BlockedRow extends Place {
  item: WorkItem
  /** Why the item cannot move, and since when: what puts it in this list. */
  blocked: NonNullable<WorkItem['blocked']>
}

/** What one team of the unit says of itself: that it has not answered yet, that it could not be read, or where its view comes from. */
export type TeamLine =
  | ({ status: 'loading' } & Place)
  | ({ status: 'failed'; failure: { error: Error; at: number } } & Place)
  | ({ status: 'ready'; source: SnapshotSource } & Place)

export interface UnitBlocked {
  teams: readonly TeamLine[]
  rows: readonly BlockedRow[]
}

/** The line of a team that has not answered (yet) or that failed. */
const unreadLine = (place: Place, state: Exclude<TeamState, { status: 'ready' }>): TeamLine =>
  state.status === 'failed' ? { status: 'failed', ...place, failure: { error: state.error, at: state.at } } : { status: 'loading', ...place }

/** The rows of the work a team that has been read says cannot move. */
const rowsOf = (place: Place, team: Team): BlockedRow[] =>
  // Stryker disable next-line ConditionalExpression,ArrayDeclaration: blockedWork lists only the items that have a blocked entry, so the check is for the type.
  blockedWork(team.view.work).flatMap((item): BlockedRow[] => (item.blocked === undefined ? [] : [{ ...place, item, blocked: item.blocked }]))

/**
 * The work of a unit's teams (the unit's and those of the units under it) that cannot move, and what each team says of itself, from the team views the viewer reads (`orgs`,
 * each org's teams as the app reads them). A team that has not answered or that failed is not one with nothing blocked: it stands as that in `teams`, and the page says so
 * (in the unit's name line while it is read, over the blocked work when it failed). A team of the unit that the viewer has no read of is none of theirs.
 */
export function blockedOf(teams: readonly UnitTeam[], orgs: readonly OrgStates[]): UnitBlocked {
  const asked = teams.flatMap((unit) => {
    const place: Place = { org: unit.org, team: unit.team, label: unit.label }
    // Nothing is known of the org's teams until the viewer is read, so each is still being read.
    // Stryker disable next-line ObjectLiteral,StringLiteral: a state that is not `failed` is read as still being read (`unreadLine`), so the literal's content does not decide.
    const state: TeamState | undefined = orgs.length === 0 ? { status: 'loading' } : orgs.find(({ org }) => org.id === unit.org)?.teams.find(({ ref }) => ref.id === unit.team)?.state
    return state === undefined ? [] : [{ place, state }]
  })
  return {
    teams: asked.map(({ place, state }) => (state.status === 'ready' ? { status: 'ready', ...place, source: state.team.source } : unreadLine(place, state))),
    rows: asked.flatMap(({ place, state }) => (state.status === 'ready' ? rowsOf(place, state.team) : [])),
  }
}
