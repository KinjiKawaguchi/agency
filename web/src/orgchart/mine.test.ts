import type { OrgChart } from '../api/clientApi'
import { toTeam, type Team } from '../api/teams'
import { sampleTeamView } from '../api/teamview'
import { mineOfOrg } from './mine'

const unit = (id: string, withTeam: boolean): OrgChart['units'][number] => ({ id, label: id, ...(withTeam ? { team: { node: 'https://node.example.com' } } : {}), holds: { people: 0, agents: 0 } })
const chart: OrgChart = { org: 'acme', label: 'Acme', version: 1, units: [unit('product', false), unit('app', true)], members: [] }
const teamWith = (mine: readonly string[], team = 'app'): Team => toTeam({ view: { ...sampleTeamView, org: 'acme', team }, viewer: 'owner', mine: [...mine], waitingOnViewer: [], source: { kind: 'local' } })

describe('what waits for the viewer in the teams of an org', () => {
  it('is the requests that are theirs in the teams of the org, as the other charts count them', () => {
    expect(mineOfOrg(chart, [teamWith(['r1', 'r2', 'r3'])], new Set())).toBe(3)
    expect(mineOfOrg(chart, [teamWith([])], new Set())).toBe(0)
  })

  it('is not a number while a team is still being read: a sum of the teams that answered would pass for the whole', () => {
    expect(mineOfOrg(chart, [], new Set(['acme/app']))).toBe('loading')
  })

  it('is not a number when a team could not be read, and says so rather than 0', () => {
    expect(mineOfOrg(chart, [], new Set())).toBe('unknown')
  })

  it('counts only the org’s own teams: another org’s team with the same id is not in it', () => {
    const other: Team = { ...teamWith(['r1']), view: { ...sampleTeamView, org: 'lab', team: 'app' } }
    expect(mineOfOrg(chart, [other], new Set())).toBe('unknown')
  })

  it('counts only units that have a team: a department holds no requests of its own', () => {
    expect(mineOfOrg({ ...chart, units: [unit('product', false), unit('studio', false)] }, [], new Set())).toBe(0)
  })
})
