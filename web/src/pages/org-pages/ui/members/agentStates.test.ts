import type { OrgChart } from '@/api/clientApi'
import type { Team } from '@/api/teams'
import { statesIn, statesOf } from './agentStates'

const team = (org: string, people: Record<string, string>) =>
  ({ view: { org, team: 'app', people: Object.entries(people).map(([id, state]) => ({ id, state, status: '' })) }, agentParties: new Map(Object.keys(people).map((id) => [id, `app-${id}`])) }) as unknown as Team
const chart = (org: string, ...agents: string[]) => ({ org, members: [...agents.map((id) => ({ id, label: id, kind: 'agent' })), { id: 'app-alice', label: 'Alice', kind: 'person' }] }) as unknown as OrgChart

describe('what the agents of an org are doing', () => {
  it('is told by the views of its own teams, and one whose state is not known has none', () => {
    const teams = [team('acme', { lead: 'working', dev: 'unknown' }), team('lab', { lead: 'idle' })]
    expect([...statesOf(teams, 'acme')]).toEqual([['app-lead', 'working']])
    expect([...statesOf(teams, 'lab')]).toEqual([['app-lead', 'idle']])
    expect([...statesOf([], 'acme')]).toEqual([])
  })

  it('offers the states that an agent of the charts is in, in one order, and none for a person or for one the chart does not have', () => {
    const teams = [team('acme', { dev: 'away', lead: 'working', alice: 'idle', gone: 'idle' })]
    expect(statesIn([chart('acme', 'app-dev', 'app-lead')], teams)).toEqual(['working', 'away'])
    expect(statesIn([chart('lab', 'app-lead')], teams)).toEqual([])
    expect(statesIn([], teams)).toEqual([])
  })
})
