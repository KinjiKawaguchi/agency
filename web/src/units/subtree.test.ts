import type { OrgChart } from '../api/clientApi'
import { teamsUnder } from './subtree'

type ChartUnit = OrgChart['units'][number]
const unit = (id: string, parent?: string, runs = false): ChartUnit => ({ id, label: id.toUpperCase(), ...(parent === undefined ? {} : { parent }), ...(runs ? { team: { node: 'https://n.example' } } : {}), holds: { people: 0, agents: 0 } })
const chart = (...units: ChartUnit[]): OrgChart => ({ org: 'acme', label: 'Acme', version: 1, shape: 2, units, members: [] })

describe('the teams of a unit and of the units under it', () => {
  const org = chart(unit('top'), unit('a', 'top', true), unit('a1', 'a', true), unit('b', 'top'), unit('b1', 'b', true), unit('other'), unit('o1', 'other', true))

  it('are the ones a harness runs, the unit’s own first, then those below in the order of the definition', () => {
    expect(teamsUnder(org, 'top').map((team) => team.team)).toEqual(['a', 'a1', 'b1'])
    expect(teamsUnder(org, 'a').map((team) => team.team)).toEqual(['a', 'a1'])
    expect(teamsUnder(org, 'b').map((team) => team.team)).toEqual(['b1'])
  })

  it('name the org and the unit’s label, and are none for a unit with no team below it or one the chart does not have', () => {
    expect(teamsUnder(org, 'a1')).toEqual([{ org: 'acme', team: 'a1', label: 'A1' }])
    expect(teamsUnder(chart(unit('x')), 'x')).toEqual([])
    expect(teamsUnder(org, 'nowhere')).toEqual([])
  })

  it('walks a loop of the chart once', () => {
    expect(teamsUnder(chart(unit('p', 'q', true), unit('q', 'p', true)), 'p').map((team) => team.team)).toEqual(['p', 'q'])
  })
})
