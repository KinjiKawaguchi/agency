import type { OrgStates, TeamState } from '../../../api/queries'
import type { Team } from '../../../api/teams'
import { sampleTeamView, type PersonStatus, type WorkItem } from '../../../api/teamview'
import type { UnitTeam } from '../../subtree'
import { participantsOf } from './participants'

const person = (change: Partial<PersonStatus>): PersonStatus => ({ id: 'backend', label: 'Backend', kind: 'agent', role: 'member', state: 'working', status: '', holding: [], ...change })
const item = (change: Partial<WorkItem>): WorkItem => ({ ref: 'app#1', title: 'A task', status: 'next', ...change })

function team(id: string, people: readonly PersonStatus[], change: { work?: readonly WorkItem[]; waiting?: readonly string[]; viewer?: string; source?: Team['source'] } = {}): Team {
  return {
    view: { ...sampleTeamView, org: 'acme', team: id, label: id.toUpperCase(), people: [...people], work: [...(change.work ?? [])] },
    viewer: change.viewer ?? 'owner',
    source: change.source ?? { kind: 'local' },
    mine: new Set(),
    waitingOnViewer: new Set(change.waiting ?? []),
    relayedFor: new Map(),
    agentParties: new Map(),
    personParties: new Map(),
  }
}

const ready = (value: Team): TeamState => ({ status: 'ready', team: value })
const unitTeam = (id: string): UnitTeam => ({ org: 'acme', team: id, label: `Unit ${id}` })
const orgOf = (id: string, ...teams: ReadonlyArray<[string, TeamState]>): OrgStates => ({
  org: { id, label: id, isRoot: true } as OrgStates['org'],
  teams: teams.map(([team, state]) => ({ ref: { id: team, label: `Unit ${team}` } as OrgStates['teams'][number]['ref'], state })),
})
const statesOf = (...teams: ReadonlyArray<[string, TeamState]>): OrgStates[] => [orgOf('acme', ...teams)]

const owner = person({ id: 'owner', label: 'Owner', kind: 'human', state: 'working' })

describe('the participants of a unit, by state', () => {
  it('puts each participant in the lane of their state, the lanes in the order of the page, and leaves out a lane with nobody', () => {
    const app = team('app', [
      owner,
      person({ id: 'a', label: 'A', state: 'away' }),
      person({ id: 'b', label: 'B', state: 'idle' }),
      person({ id: 'c', label: 'C', state: 'working' }),
      person({ id: 'd', label: 'D', state: 'idle', waitingOn: { kind: 'lead' } }),
      person({ id: 'e', label: 'E', state: 'working', kind: 'human' }),
    ], { waiting: ['e'] })
    const { lanes } = participantsOf([unitTeam('app')], statesOf(['app', ready(app)]))
    expect(lanes.map((lane) => [lane.presence, lane.rows.map((row) => row.person.id)])).toEqual([
      ['needs-you', ['e']],
      ['working', ['c']],
      ['waiting', ['d']],
      ['idle', ['b']],
      ['away', ['a']],
    ])
  })

  it('does not list the viewer, whom the team names by its own name', () => {
    const app = team('app', [owner, person({ id: 'a' })])
    const { lanes } = participantsOf([unitTeam('app')], statesOf(['app', ready(app)]))
    expect(lanes.flatMap((lane) => lane.rows.map((row) => row.person.id))).toEqual(['a'])
  })

  it('lists a person of a team the team’s unit has under it, with the team they were read in', () => {
    const app = team('app', [person({ id: 'a' })])
    const web = team('web', [person({ id: 'a', label: 'A' })])
    const { lanes } = participantsOf([unitTeam('app'), unitTeam('web')], statesOf(['app', ready(app)], ['web', ready(web)]))
    expect(lanes[0]?.rows.map((row) => [row.team, row.label])).toEqual([['app', 'Unit app'], ['web', 'Unit web']])
  })

  it('keeps the order the team gives within a lane', () => {
    const app = team('app', [person({ id: 'z' }), person({ id: 'a' }), person({ id: 'm' })])
    const { lanes } = participantsOf([unitTeam('app')], statesOf(['app', ready(app)]))
    expect(lanes[0]?.rows.map((row) => row.person.id)).toEqual(['z', 'a', 'm'])
  })
})

describe('what each team of a unit says of itself', () => {
  it('counts those working of those listed, the viewer left out, and those waiting on the viewer', () => {
    const app = team('app', [owner, person({ id: 'a', state: 'working' }), person({ id: 'b', state: 'idle' }), person({ id: 'c', state: 'working', kind: 'human' })], { waiting: ['c'] })
    const [line] = participantsOf([unitTeam('app')], statesOf(['app', ready(app)])).teams
    expect(line).toMatchObject({ status: 'ready', team: 'app', label: 'Unit app', working: 2, total: 3, waitingOnYou: 1 })
  })

  it('does not count a person who waits on the viewer twice, nor one the team does not list', () => {
    const app = team('app', [person({ id: 'a', state: 'idle' })], { waiting: ['a', 'ghost'] })
    const [line] = participantsOf([unitTeam('app')], statesOf(['app', ready(app)])).teams
    expect(line).toMatchObject({ working: 0, total: 1, waitingOnYou: 1 })
  })

  it('carries the copied view’s source, so that its age is said', () => {
    const source = { kind: 'replica', fetchedAt: '2026-12-04T01:00:00Z', triedAt: '2026-12-04T02:00:00Z', error: 'unreachable' } as const
    const [line] = participantsOf([unitTeam('app')], statesOf(['app', ready(team('app', [], { source }))])).teams
    expect(line).toMatchObject({ status: 'ready', source })
  })

  it('says a team that failed, and a team still being read, as that, with no count and no participants from it', () => {
    const failure = { status: 'failed', error: new Error('down'), at: 7 } as const
    const result = participantsOf([unitTeam('app'), unitTeam('web')], statesOf(['app', failure], ['web', { status: 'loading' }]))
    expect(result.teams).toEqual([
      { status: 'failed', org: 'acme', team: 'app', label: 'Unit app', failure: { error: failure.error, at: 7 } },
      { status: 'loading', org: 'acme', team: 'web', label: 'Unit web' },
    ])
    expect(result.lanes).toEqual([])
    expect(result.blocked).toEqual([])
  })

  it('has every team loading until the viewer’s teams are read', () => {
    const result = participantsOf([unitTeam('app')], [])
    expect(result.teams).toEqual([{ status: 'loading', org: 'acme', team: 'app', label: 'Unit app' }])
  })

  it('leaves out a team of the unit that the viewer has no read of, which is no team of theirs to count', () => {
    expect(participantsOf([unitTeam('other')], statesOf(['app', ready(team('app', []))])).teams).toEqual([])
  })

  it('keeps what the teams that answered say while another has not', () => {
    const result = participantsOf([unitTeam('app'), unitTeam('web')], statesOf(['app', ready(team('app', [person({ id: 'a' })]))], ['web', { status: 'loading' }]))
    expect(result.lanes.flatMap((lane) => lane.rows.map((row) => row.person.id))).toEqual(['a'])
    expect(result.isComplete).toBe(false)
  })

  it('is complete when every team of the unit answered', () => {
    expect(participantsOf([unitTeam('app')], statesOf(['app', ready(team('app', []))])).isComplete).toBe(true)
  })
})

describe('which org a team is read in', () => {
  it('is the team’s own org, whatever order the orgs are in, and an org the viewer has no read of has no team to count', () => {
    const lab = { ...unitTeam('app'), org: 'lab', label: 'Lab app' }
    const acme = team('app', [person({ id: 'a' })])
    const labTeam = team('app', [person({ id: 'b' }), person({ id: 'c' })])
    const orgs = [orgOf('lab', ['app', ready(labTeam)]), orgOf('acme', ['app', ready(acme)])]
    expect(participantsOf([unitTeam('app')], orgs).teams).toMatchObject([{ org: 'acme', total: 1 }])
    expect(participantsOf([lab], orgs).teams).toMatchObject([{ org: 'lab', total: 2 }])
    expect(participantsOf([{ ...lab, org: 'club' }], orgs).teams).toEqual([])
  })
})

describe('the blocked work of a unit', () => {
  const blocked = (ref: string) => item({ ref, blocked: { reason: 'needsDecision', since: '2026-12-01' } })

  it('lists the blocked rows of every team, with the team, and not the work that moves', () => {
    const app = team('app', [], { work: [blocked('app#1'), item({ ref: 'app#2', status: 'inProgress' }), item({ ref: 'app#3', status: 'done' })] })
    const web = team('web', [], { work: [blocked('web#9')] })
    const { blocked: rows } = participantsOf([unitTeam('app'), unitTeam('web')], statesOf(['app', ready(app)], ['web', ready(web)]))
    expect(rows.map((row) => [row.team, row.item.ref])).toEqual([['app', 'app#1'], ['web', 'web#9']])
  })

  it('is empty, and not a failure, when nothing is blocked', () => {
    expect(participantsOf([unitTeam('app')], statesOf(['app', ready(team('app', []))])).blocked).toEqual([])
  })
})
