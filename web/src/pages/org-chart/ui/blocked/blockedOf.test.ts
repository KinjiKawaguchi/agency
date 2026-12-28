import type { TeamState } from '@/api/queries'
import type { OrgStates } from '@/teams/useTeams'
import type { Team } from '@/api/teams'
import { sampleTeamView, type WorkItem } from '@/api/teamview'
import type { UnitTeam } from '../../model/subtree'
import { blockedOf } from './blockedOf'

const item = (change: Partial<WorkItem>): WorkItem => ({ ref: 'app#1', title: 'A task', status: 'next', ...change })

function team(id: string, change: { work?: readonly WorkItem[]; source?: Team['source'] } = {}): Team {
  return {
    view: { ...sampleTeamView, org: 'acme', team: id, label: id.toUpperCase(), people: [], work: [...(change.work ?? [])] },
    viewer: 'owner',
    source: change.source ?? { kind: 'local' },
    mine: new Set(),
    waitingOnViewer: new Set(),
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

describe('what each team of a unit says of itself', () => {
  it('is a ready line of the team that was read, with its label', () => {
    const app = team('app')
    const [line] = blockedOf([unitTeam('app')], statesOf(['app', ready(app)])).teams
    expect(line).toMatchObject({ status: 'ready', team: 'app', label: 'Unit app' })
  })

  it('carries the copied view’s source, so that its age is said', () => {
    const source = { kind: 'replica', fetchedAt: '2026-12-04T01:00:00Z', triedAt: '2026-12-04T02:00:00Z', error: 'unreachable' } as const
    const [line] = blockedOf([unitTeam('app')], statesOf(['app', ready(team('app', { source }))])).teams
    expect(line).toMatchObject({ status: 'ready', source })
  })

  it('says a team that failed, and a team still being read, as that, with no work from it', () => {
    const failure = { status: 'failed', error: new Error('down'), at: 7 } as const
    const result = blockedOf([unitTeam('app'), unitTeam('web')], statesOf(['app', failure], ['web', { status: 'loading' }]))
    expect(result.teams).toEqual([
      { status: 'failed', org: 'acme', team: 'app', label: 'Unit app', failure: { error: failure.error, at: 7 } },
      { status: 'loading', org: 'acme', team: 'web', label: 'Unit web' },
    ])
    expect(result.rows).toEqual([])
  })

  it('has every team loading until the viewer’s teams are read', () => {
    const result = blockedOf([unitTeam('app')], [])
    expect(result.teams).toEqual([{ status: 'loading', org: 'acme', team: 'app', label: 'Unit app' }])
  })

  it('leaves out a team of the unit that the viewer has no read of, which is no team of theirs to count', () => {
    expect(blockedOf([unitTeam('other')], statesOf(['app', ready(team('app'))])).teams).toEqual([])
  })
})

describe('which org a team is read in', () => {
  it('is the team’s own org, whatever order the orgs are in, and an org the viewer has no read of has no team to count', () => {
    const lab = { ...unitTeam('app'), org: 'lab', label: 'Lab app' }
    const acme = team('app')
    const labTeam = team('app')
    const orgs = [orgOf('lab', ['app', ready(labTeam)]), orgOf('acme', ['app', ready(acme)])]
    expect(blockedOf([unitTeam('app')], orgs).teams).toMatchObject([{ org: 'acme', status: 'ready' }])
    expect(blockedOf([lab], orgs).teams).toMatchObject([{ org: 'lab', status: 'ready' }])
    expect(blockedOf([{ ...lab, org: 'club' }], orgs).teams).toEqual([])
  })
})

describe('the blocked work of a unit', () => {
  const blocked = (ref: string) => item({ ref, blocked: { reason: 'needsDecision', since: '2026-12-01' } })

  it('lists the blocked rows of every team, with the team, and not the work that moves', () => {
    const app = team('app', { work: [blocked('app#1'), item({ ref: 'app#2', status: 'inProgress' }), item({ ref: 'app#3', status: 'done' })] })
    const web = team('web', { work: [blocked('web#9')] })
    const { rows } = blockedOf([unitTeam('app'), unitTeam('web')], statesOf(['app', ready(app)], ['web', ready(web)]))
    expect(rows.map((row) => [row.team, row.item.ref])).toEqual([['app', 'app#1'], ['web', 'web#9']])
  })

  it('is empty, and not a failure, when nothing is blocked', () => {
    expect(blockedOf([unitTeam('app')], statesOf(['app', ready(team('app'))])).rows).toEqual([])
  })
})
