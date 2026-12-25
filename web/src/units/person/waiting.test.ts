import type { OrgStates } from '../../teams/useTeams'
import { sampleTeamView } from '../../api/teamview'
import { teamOf } from '../../test/views'
import { waitingInOrg, waitingInOrgOf } from './waiting'

const ref = (id: string, label: string) => ({ id, label, location: { kind: 'local' } }) as unknown as OrgStates['teams'][number]['ref']
const org = (teams: OrgStates['teams']): OrgStates => ({ org: { id: sampleTeamView.org, label: 'Acme', isRoot: true, teams: teams.map(({ ref: one }) => one) }, teams })
const app = teamOf(sampleTeamView)
const first = sampleTeamView.requests[0]?.id ?? ''
const web = teamOf({ ...sampleTeamView, team: 'web', label: 'Web' }, 'owner', [first])

describe('what waits for the owner in one org', () => {
  it('gives the count of each team that was read, the sum of which is not the number of teams', () => {
    const known = waitingInOrg(org([{ ref: ref('app', 'App'), state: { status: 'ready', team: app } }, { ref: ref('web', 'Web'), state: { status: 'ready', team: web } }]))
    expect(known).toEqual({ status: 'known', perTeam: [{ team: 'App', count: app.mine.size }, { team: 'Web', count: 1 }], unread: [] })
    expect(app.mine.size).toBeGreaterThan(1)
  })

  it('is still being read while a team of the org has not answered, and says nothing of a count until then', () => {
    const states = org([{ ref: ref('app', 'App'), state: { status: 'ready', team: app } }, { ref: ref('web', 'Web'), state: { status: 'loading' } }])
    expect(waitingInOrg(states)).toEqual({ status: 'loading' })
  })

  it('names a team that could not be read and keeps the counts of the others, so that none is given as the whole', () => {
    const states = org([{ ref: ref('app', 'App'), state: { status: 'ready', team: app } }, { ref: ref('web', 'Web'), state: { status: 'failed', error: new Error('down'), at: 0 } }])
    expect(waitingInOrg(states)).toEqual({ status: 'known', perTeam: [{ team: 'App', count: app.mine.size }], unread: ['Web'] })
  })

  it('has nothing waiting in an org the account lists no teams for', () => {
    expect(waitingInOrg(undefined)).toEqual({ status: 'known', perTeam: [], unread: [] })
  })

  it('reads the org with the id asked for, not the first of the account’s orgs', () => {
    const other: OrgStates = { org: { id: 'lab', label: 'Lab', isRoot: false, teams: [] }, teams: [{ ref: ref('research', 'Research'), state: { status: 'failed', error: new Error('down'), at: 0 } }] }
    const mine = org([{ ref: ref('app', 'App'), state: { status: 'ready', team: app } }])
    expect(waitingInOrgOf([other, mine], sampleTeamView.org)).toEqual({ status: 'known', perTeam: [{ team: 'App', count: app.mine.size }], unread: [] })
    expect(waitingInOrgOf([other, mine], 'lab')).toEqual({ status: 'known', perTeam: [], unread: ['Research'] })
  })
})
