import type { Me } from '../api/clientApi'
import { teamLabelOf } from './decided'

const team = (id: string, label: string): Me['orgs'][number]['teams'][number] => ({ id, label, location: 'local' })
const org = (id: string, label: string, teams: Me['orgs'][number]['teams']): Me['orgs'][number] => ({ id, label, isRoot: true, teams })
const me = (orgs: Me['orgs']): Me => ({ account: { id: 'alice', label: 'Alice', fingerprint: 'a1' }, orgs, funding: [] })

const acme = org('acme', 'Acme', [team('app', 'App'), team('site', 'Site')])
const lab = org('lab', 'Lab', [team('app', 'Lab app')])

describe('the team a decision was made in', () => {
  it('is the team’s label alone while the account is in one org', () => {
    expect(teamLabelOf(me([acme]), { org: 'acme', team: 'site' })).toBe('Site')
  })

  it('is its id when the org no longer lists it', () => {
    expect(teamLabelOf(me([acme]), { org: 'acme', team: 'gone' })).toBe('gone')
  })

  it('is said with its org’s label once the account is in more than one, and is the team of that org', () => {
    expect(teamLabelOf(me([acme, lab]), { org: 'lab', team: 'app' })).toBe('Lab / Lab app')
    expect(teamLabelOf(me([acme, lab]), { org: 'acme', team: 'app' })).toBe('Acme / App')
  })

  it('names an org the account is no longer in by its id, and its team by its id', () => {
    expect(teamLabelOf(me([acme, lab]), { org: 'gone', team: 'app' })).toBe('gone / app')
    expect(teamLabelOf(me([acme]), { org: 'gone', team: 'app' })).toBe('app')
  })
})
