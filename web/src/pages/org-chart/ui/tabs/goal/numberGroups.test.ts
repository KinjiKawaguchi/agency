import type { Kpi } from '../../../../../../../bindings/Kpi'
import { groupsOf, ungrouped } from './numberGroups'

const kpi = (id: string): Kpi => ({ id, label: id, kind: 'product', unit: 'count', goodWhen: 'higher' })
const source = (of: string, plugin: string) => ({ kpi: of, unit: 'app', plugin, output: 'out' })
const read = (groups: ReturnType<typeof groupsOf>) => groups.map(({ from, kpis }) => [from, kpis.map((one) => one.id)])

describe('the numbers, by where they come from', () => {
  it('stands each plugin’s numbers together, in the order of the numbers, and the ones entered by hand after them', () => {
    const groups = groupsOf([kpi('a'), kpi('b'), kpi('c'), kpi('d')], [source('b', 'uptime'), source('c', 'deps'), source('d', 'uptime')])
    expect(read(groups)).toEqual([[{ plugin: 'uptime' }, ['b', 'd']], [{ plugin: 'deps' }, ['c']], ['hand', ['a']]])
  })

  it('has no group of numbers entered by hand when a plugin gives every one', () => {
    expect(read(groupsOf([kpi('a')], [source('a', 'uptime')]))).toEqual([[{ plugin: 'uptime' }, ['a']]])
  })

  it('has one group of those entered by hand when no plugin gives any, and leaves out a source for a number that is not a choice', () => {
    expect(read(groupsOf([kpi('a')], [source('z', 'uptime')]))).toEqual([['hand', ['a']]])
  })

  it('stands them all in one group with no heading while where they come from is not known', () => {
    expect(read(ungrouped([kpi('a'), kpi('b')]))).toEqual([[undefined, ['a', 'b']]])
  })
})
