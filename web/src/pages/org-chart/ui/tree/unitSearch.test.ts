import type { OrgChart } from '@/api/clientApi'
import { treeOf } from '../../model/unitModel'
import { narrowTree, searchTree, unitsAbove } from './unitSearch'

type ChartUnit = OrgChart['units'][number]
type ChartMember = OrgChart['members'][number]
const unit = (id: string, label: string, parent?: string): ChartUnit => ({ id, label, ...(parent === undefined ? {} : { parent }), holds: { people: 0, agents: 0 } })
const member = (id: string, label: string, place?: string): ChartMember => ({ id, label, kind: 'person', heads: [], ...(place === undefined ? {} : { unit: place }) }) as unknown as ChartMember
const chart: OrgChart = {
  org: 'acme',
  label: 'Acme',
  version: 1,
  shape: 2,
  units: [unit('product', 'Product'), unit('dev', 'Development', 'product'), unit('mobile', 'Mobile web', 'dev'), unit('web', 'Web', 'dev'), unit('sales', '営業センター')],
  members: [member('alice', 'Alice', 'web'), member('alice-2', 'Alice', 'sales'), member('bob', 'Bob', 'dev'), member('hanako', '花子', 'sales'), member('carol', 'Carol')],
}
const tree = treeOf(chart)
const found = (query: string) => searchTree(chart, tree, query).map((hit) => (hit.kind === 'member' ? hit.member.id : hit.id))

describe('the search of the tree', () => {
  it('finds nothing for an empty field', () => expect(found('  ')).toEqual([]))

  it('lists units before members, and a name that starts with the word before one that only holds it', () => {
    expect(found('web')).toEqual(['web', 'mobile'])
    expect(found('b')).toEqual(['mobile', 'web', 'bob'])
  })

  it('does not list all that is under a unit for the unit’s name alone', () => expect(found('product')).toEqual(['product']))

  it('tells two of the same name apart by a word of the units above', () => {
    expect(found('alice')).toEqual(['alice', 'alice-2'])
    expect(found('alice 営業')).toEqual(['alice-2'])
    expect(found('product alice')).toEqual(['alice'])
    expect(found('alice nowhere')).toEqual([])
  })

  it('finds a name by its id, and in any width, case and kana', () => {
    expect(found('hanako')).toEqual(['hanako'])
    expect(found('ＣＡＲＯＬ')).toEqual(['carol'])
    expect(found('せんたー')).toEqual(['sales'])
  })

  it('says the units above from the top one: without the unit itself, and with the one a member sits in', () => {
    expect(searchTree(chart, tree, 'web')[0]?.path).toEqual(['Product', 'Development'])
    expect(searchTree(chart, tree, 'bob')[0]?.path).toEqual(['Product', 'Development'])
    expect(searchTree(chart, tree, 'carol')[0]?.path).toEqual([])
  })

  it('names the units that are open when a match is a row', () => {
    const above = (query: string) => searchTree(chart, tree, query).slice(0, 1).flatMap((hit) => unitsAbove(tree, hit))
    expect(above('web')).toEqual(['product', 'dev'])
    expect(above('bob')).toEqual(['product', 'dev'])
    expect(above('carol')).toEqual([])
  })

  it('finds a place no one has taken, by its name and the units above', () => {
    const seated: OrgChart = { ...chart, seats: [{ id: 's-web', label: 'Designer', unit: 'web' }, { id: 's-none', label: 'Designer' }] }
    const hits = searchTree(seated, treeOf(seated), 'designer')
    expect(hits.map((hit) => hit.kind)).toEqual(['seat', 'seat'])
    expect(hits[0]?.path).toEqual(['Product', 'Development', 'Web'])
    expect(searchTree(seated, treeOf(seated), 'mobile designer')).toEqual([])
  })
})

describe('what a search leaves of the tree', () => {
  const narrowedBy = (query: string) => {
    const narrowed = narrowTree(tree, searchTree(chart, tree, query))
    return { whole: [...narrowed.whole], on: [...narrowed.on].sort(), people: [...narrowed.people], seats: [...narrowed.seats] }
  }

  it('keeps a unit found by its name whole, with the way to it', () => {
    expect(narrowedBy('mobile')).toEqual({ whole: ['mobile'], on: ['dev', 'mobile', 'product'], people: [], seats: [] })
  })

  it('keeps of a member found the way to their unit and no more', () => {
    expect(narrowedBy('bob')).toEqual({ whole: [], on: ['dev', 'product'], people: ['bob'], seats: [] })
    expect(narrowedBy('carol')).toEqual({ whole: [], on: [], people: ['carol'], seats: [] })
  })
})
