import type { ShownAgent } from '@/api/conversationAnswers'
import { agentKey, orgKey, unitKey, type Choice, type PlaceOf } from '@/features/conversation-list'
import { leavingOut, standOf, taking, treeOf, type Node } from './tree'

const agent = (label: string, team: string, org = 'acme'): ShownAgent => ({ org, team, teamLabel: team, talkWith: label, label, isAwaitingReply: false, takesCustody: [] })

const agents = [agent('lead', 'app'), agent('designer', 'web'), agent('ops', 'infra')]
const ABOVE: Record<string, readonly { id: string; label: string }[]> = {
  app: [{ id: 'product', label: 'Product' }],
  web: [{ id: 'product', label: 'Product' }],
  infra: [
    { id: 'base', label: 'Base' },
    { id: 'live', label: 'Live' },
  ],
}
const placeOf: PlaceOf = (one) => ({ above: ABOVE[one.team], also: [] })
const orgs = [{ id: 'acme', label: 'Acme' }]

const shape = (nodes: readonly Node[]): unknown[] => nodes.map((node) => (node.under.length === 0 ? node.name : [[...node.above, node.name].join('/'), shape(node.under)]))
const find = (nodes: readonly Node[], name: string): Node => {
  const all = (list: readonly Node[]): readonly Node[] => list.flatMap((node) => [node, ...all(node.under)])
  return all(nodes).find((node) => node.name === name)!
}
const keys = (chosen: readonly Choice[]) => chosen.map((choice) => choice.key)

describe('the tree of the filter', () => {
  it('has the units above each team, and joins a unit that holds nothing but one unit to that one', () => {
    expect(shape(treeOf(agents, placeOf, orgs))).toEqual([
      ['Product', [['app', ['lead']], ['web', ['designer']]]],
      ['Base/Live/infra', ['ops']],
    ])
  })

  it('says the org to one who belongs to more than one, on a line of its own', () => {
    const two = [...orgs, { id: 'other', label: 'Other' }]
    expect(shape(treeOf([agent('lead', 'app'), agent('scout', 'lab', 'other')], () => ({ above: undefined, also: [] }), two))).toEqual([
      ['Acme', [['app', ['lead']]]],
      ['Other', [['lab', ['scout']]]],
    ])
  })
})

describe('choosing in the tree', () => {
  const top = treeOf(agents, placeOf, orgs)

  it('takes a unit for all under it, in place of what was chosen there', () => {
    const chosen = taking(taking([], find(top, 'lead')), find(top, 'Product'))
    expect(keys(chosen)).toEqual([unitKey('acme', 'product')])
    expect(standOf(find(top, 'Product'), new Set(keys(chosen)))).toBe('all')
  })

  it('says a unit is partly chosen, and wholly once all under it are', () => {
    const app = new Set([unitKey('acme', 'app')])
    expect(standOf(find(top, 'Product'), app)).toBe('some')
    expect(standOf(find(top, 'Product'), new Set([...app, unitKey('acme', 'web')]))).toBe('all')
    expect(standOf(find(top, 'Product'), new Set([orgKey('acme')]))).toBe('none')
  })

  it('keeps the rest of a chosen unit when one under it is taken out', () => {
    const chosen = leavingOut(taking([], find(top, 'Product')), top, find(top, 'lead'))
    expect(keys(chosen)).toEqual([unitKey('acme', 'web')])
  })

  it('takes out a line that is chosen itself', () => {
    const lead = find(top, 'lead')
    expect(lead.key).toBe(agentKey(agents[0]!))
    expect(leavingOut(taking([], lead), top, lead)).toEqual([])
  })
})
