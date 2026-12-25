import type { TeamState } from '../../api/queries'
import type { OrgStates } from '../../teams/useTeams'
import type { Team } from '../../api/teams'
import { sampleTeamView, type PersonStatus, type TeamRequest } from '../../api/teamview'
import { awaitedBy, headStateOf, membershipsOf, urgentPresence } from './presence'

const person = (change: Partial<PersonStatus>): PersonStatus => ({ id: 'backend', label: 'Backend', kind: 'agent', role: 'member', state: 'working', status: '', holding: [], ...change })
const request = (id: string, blocks: string[]): TeamRequest => ({ ...(sampleTeamView.requests[0] as TeamRequest), id, title: `Title ${id}`, blocks })
function team(id: string, people: PersonStatus[], waiting: string[] = [], requests: TeamRequest[] = []): Team {
  return { view: { ...sampleTeamView, org: 'acme', team: id, people, requests }, viewer: 'owner', source: { kind: 'local' }, mine: new Set(), waitingOnViewer: new Set(waiting), relayedFor: new Map(), agentParties: new Map(), personParties: new Map() }
}
const statesOf = (...teams: ReadonlyArray<[string, TeamState]>): OrgStates => ({
  org: { id: 'acme', label: 'Acme', isRoot: true } as OrgStates['org'],
  teams: teams.map(([id, state]) => ({ ref: { id, label: id } as OrgStates['teams'][number]['ref'], state })),
})
const ready = (value: Team): TeamState => ({ status: 'ready', team: value })

describe('where a member is among the participants of the teams', () => {
  it('finds the participant each team names for them, and none in a team that has not answered or that does not name them', () => {
    const app = team('app', [person({ id: 'backend' })])
    const web = team('web', [person({ id: 'other' })])
    const states = statesOf(['app', ready(app)], ['web', ready(web)], ['docs', { status: 'loading' }], ['ops', { status: 'failed', error: new Error('down'), at: 1 }])
    const found = membershipsOf(states, new Map([['acme/app', 'backend'], ['acme/web', 'missing'], ['acme/docs', 'x'], ['acme/ops', 'y']]))
    expect(found.map((one) => [one.team.view.team, one.person.id])).toEqual([['app', 'backend']])
  })

  it('finds none before the teams are read', () => {
    expect(membershipsOf(undefined, new Map([['acme/app', 'backend']]))).toEqual([])
  })

  it('works out the presence from the node’s own list of who waits for the viewer', () => {
    const app = team('app', [person({ id: 'backend' })], ['backend'])
    expect(membershipsOf(statesOf(['app', ready(app)]), new Map([['acme/app', 'backend']]))[0]?.presence).toBe('needs-you')
  })
})

describe('what a member needs from the viewer, across their teams', () => {
  const memberships = (...parts: Array<[string, PersonStatus, string[]]>) =>
    membershipsOf(statesOf(...parts.map(([id, one, waiting]): [string, TeamState] => [id, ready(team(id, [one], waiting))])), new Map(parts.map(([id, one]) => [`acme/${id}`, one.id])))

  it('is the viewer’s turn when any team says they wait for the viewer, before waiting on someone else', () => {
    const found = memberships(['app', person({ waitingOn: { kind: 'lead' } }), []], ['web', person({}), ['backend']])
    expect(urgentPresence(found)).toBe('needs-you')
  })

  it('is waiting when the only thing they wait on is someone else, and nothing when they wait on nobody, whatever they are doing', () => {
    expect(urgentPresence(memberships(['app', person({ waitingOn: { kind: 'lead' } }), []]))).toBe('waiting')
    expect(urgentPresence(memberships(['app', person({ state: 'working' }), []]))).toBeUndefined()
    expect(urgentPresence(memberships(['app', person({ state: 'away' }), []]))).toBeUndefined()
    expect(urgentPresence([])).toBeUndefined()
  })
})

describe('the requests a member waits on the viewer for', () => {
  it('are the team’s requests that block them, in the teams where they wait for the viewer, and none in a team where they do not', () => {
    const app = team('app', [person({ id: 'backend' })], ['backend'], [request('r1', ['backend']), request('r2', ['frontend']), request('r3', ['backend', 'x'])])
    const web = team('web', [person({ id: 'backend' })], [], [request('r4', ['backend'])])
    const found = membershipsOf(statesOf(['app', ready(app)], ['web', ready(web)]), new Map([['acme/app', 'backend'], ['acme/web', 'backend']]))
    expect(awaitedBy(found).map(({ team: from, request: one }) => [from.view.team, one.id])).toEqual([['app', 'r1'], ['app', 'r3']])
  })
})

describe('what the page says of a member beside their kind', () => {
  const working = { state: 'working', since: '2026-12-04T01:00:00Z' } as const

  it('is the state the team gives, with the time it changed', () => {
    expect(headStateOf(undefined, working)).toEqual({ word: 'working', since: '2026-12-04T01:00:00Z' })
    expect(headStateOf(undefined, { state: 'away', since: undefined })).toEqual({ word: 'away', since: undefined })
  })

  it('is the viewer’s turn, or waiting on someone else, in place of the state, with no time, since the time is the state’s', () => {
    expect(headStateOf('needs-you', working)).toEqual({ word: 'needs-you', since: undefined })
    expect(headStateOf('waiting', { state: 'idle', since: undefined })).toEqual({ word: 'waiting', since: undefined })
  })

  it('is nothing for a state that is not known, and the urgent word alone when the state is not known', () => {
    expect(headStateOf(undefined, { state: 'unknown', since: '2026-12-04T01:00:00Z' })).toBeUndefined()
    expect(headStateOf(undefined, undefined)).toBeUndefined()
    expect(headStateOf('needs-you', { state: 'unknown', since: '2026-12-04T01:00:00Z' })).toEqual({ word: 'needs-you', since: undefined })
    expect(headStateOf('waiting', undefined)).toEqual({ word: 'waiting', since: undefined })
  })
})
