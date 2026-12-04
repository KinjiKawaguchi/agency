import type { SnapshotSource } from '../../../api/clientApi'
import type { OrgStates, TeamState } from '../../../api/queries'
import type { Team } from '../../../api/teams'
import type { PersonStatus, WorkItem } from '../../../api/teamview'
import { presenceOf, type Presence } from '../../../people/state'
import { blockedWork } from '../../../people/work'
import type { UnitTeam } from '../../subtree'

/** The lanes of the participants, in the order they are drawn: the ones who wait on the viewer first. */
export const LANES = ['needs-you', 'working', 'waiting', 'idle', 'away'] as const satisfies readonly Presence[]

interface Place {
  org: string
  team: string
  /** The unit's name for the team. */
  label: string
}

export interface ParticipantRow extends Place {
  person: PersonStatus
  presence: Presence
}

export interface BlockedRow extends Place {
  item: WorkItem
  /** Why the item cannot move, and since when: what puts it in this list. */
  blocked: NonNullable<WorkItem['blocked']>
}

/** What one team of the unit says of itself: that it has not answered yet, that it could not be read, or its counts. */
export type TeamLine =
  | ({ status: 'loading' } & Place)
  | ({ status: 'failed'; failure: { error: Error; at: number } } & Place)
  | ({ status: 'ready'; source: SnapshotSource; working: number; total: number; waitingOnYou: number } & Place)

export interface UnitParticipants {
  teams: readonly TeamLine[]
  /** The lanes that have someone in them. */
  lanes: ReadonlyArray<{ presence: Presence; rows: readonly ParticipantRow[] }>
  blocked: readonly BlockedRow[]
  /** Every team of the unit has answered: a total of what is listed is then a total of the unit. */
  isComplete: boolean
}

/** The line of a team that has not answered (yet) or that failed. */
const unreadLine = (place: Place, state: Exclude<TeamState, { status: 'ready' }>): TeamLine =>
  state.status === 'failed' ? { status: 'failed', ...place, failure: { error: state.error, at: state.at } } : { status: 'loading', ...place }

/** The line of a team that has been read, and what it lists. */
function readTeam(place: Place, team: Team): { line: TeamLine; rows: ParticipantRow[]; blocked: BlockedRow[] } {
  const others = team.view.people.filter((person) => person.id !== team.viewer)
  const rows = others.map((person): ParticipantRow => ({ ...place, person, presence: presenceOf(person, team.waitingOnViewer) }))
  return {
    line: { status: 'ready', ...place, source: team.source, working: others.filter((person) => person.state === 'working').length, total: others.length, waitingOnYou: rows.filter((row) => row.presence === 'needs-you').length },
    rows,
    blocked: blockedWork(team.view.work).flatMap((item): BlockedRow[] => {
      // Stryker disable next-line ConditionalExpression,ArrayDeclaration: blockedWork lists only the items that have a blocked entry, so the check is for the type.
      return item.blocked === undefined ? [] : [{ ...place, item, blocked: item.blocked }]
    }),
  }
}

/**
 * The people and agents of a unit's teams (the unit's and those of the units under it) by what they are doing, what each team says of itself, and the work that cannot move,
 * from the team views the viewer reads (`orgs`, each org's teams as the app reads them). A team that has not answered or that failed contributes nothing and is said as that: none
 * of it is counted as nobody. The viewer is not listed among the participants (the team addresses them by a name of its own), and a team of the unit that the viewer has no read of
 * is none of theirs.
 */
export function participantsOf(teams: readonly UnitTeam[], orgs: readonly OrgStates[]): UnitParticipants {
  const asked = teams.flatMap((unit) => {
    const place: Place = { org: unit.org, team: unit.team, label: unit.label }
    // Nothing is known of the org's teams until the viewer is read, so each is still being read.
    // Stryker disable next-line ObjectLiteral,StringLiteral: a state that is not `failed` is read as still being read (`unreadLine`), so the literal's content does not decide.
    const state: TeamState | undefined = orgs.length === 0 ? { status: 'loading' } : orgs.find(({ org }) => org.id === unit.org)?.teams.find(({ ref }) => ref.id === unit.team)?.state
    return state === undefined ? [] : [{ place, state }]
  })
  // Stryker disable next-line ArrayDeclaration: a team not read lists nobody, and a row that is not one has no state, so no lane takes it; the blocked list is pinned by its own test.
  const parts = asked.map(({ place, state }) => (state.status === 'ready' ? readTeam(place, state.team) : { line: unreadLine(place, state), rows: [], blocked: [] }))
  const rows = parts.flatMap((part) => part.rows)
  return {
    teams: parts.map((part) => part.line),
    lanes: LANES.map((presence) => ({ presence, rows: rows.filter((row) => row.presence === presence) })).filter((lane) => lane.rows.length > 0),
    blocked: parts.flatMap((part) => part.blocked),
    isComplete: asked.every(({ state }) => state.status === 'ready'),
  }
}
