import type { SnapshotSource } from '../../../api/clientApi'
import type { OrgStates, TeamState } from '../../../api/queries'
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

/**
 * The people and agents of a unit's teams (the unit's and those of the units under it) by what they are doing, what each team says of itself, and the work that cannot move,
 * from the team views the viewer reads. A team that has not answered or that failed contributes nothing and is said as that: none of it is counted as nobody. The viewer is not
 * listed among the participants (the team addresses them by a name of its own), and a team of the unit that the viewer has no read of is none of theirs.
 */
export function participantsOf(teams: readonly UnitTeam[], states: OrgStates | undefined): UnitParticipants {
  const lines: TeamLine[] = []
  const rows: ParticipantRow[] = []
  const blocked: BlockedRow[] = []
  for (const unit of teams) {
    const place: Place = { org: unit.org, team: unit.team, label: unit.label }
    const state: TeamState | undefined = states === undefined ? { status: 'loading' } : states.teams.find(({ ref }) => ref.id === unit.team)?.state
    if (state === undefined) continue
    if (state.status === 'loading') lines.push({ status: 'loading', ...place })
    else if (state.status === 'failed') lines.push({ status: 'failed', ...place, failure: { error: state.error, at: state.at } })
    else {
      const { team } = state
      const others = team.view.people.filter((person) => person.id !== team.viewer)
      const listed = others.map((person): ParticipantRow => ({ ...place, person, presence: presenceOf(person, team.waitingOnViewer) }))
      rows.push(...listed)
      blocked.push(...blockedWork(team.view.work).map((item): BlockedRow => ({ ...place, item })))
      lines.push({
        status: 'ready',
        ...place,
        source: team.source,
        working: others.filter((person) => person.state === 'working').length,
        total: others.length,
        waitingOnYou: listed.filter((row) => row.presence === 'needs-you').length,
      })
    }
  }
  return {
    teams: lines,
    lanes: LANES.map((presence) => ({ presence, rows: rows.filter((row) => row.presence === presence) })).filter((lane) => lane.rows.length > 0),
    blocked,
    isComplete: lines.every((line) => line.status === 'ready'),
  }
}
