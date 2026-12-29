import type { ShownAgent } from '@/api/conversationAnswers'
import { agentsIn, agentsNamed, choicesInForce, countsOf, shownOf } from './agentFilter'
import { agentKey, orgKey, unitKey, type Choice, type PlaceOf } from './place'

const agent = (label: string, team: string, over: Partial<ShownAgent> = {}): ShownAgent => ({
  org: 'acme',
  team: team.toLowerCase(),
  teamLabel: team,
  talkWith: label.toLowerCase(),
  label,
  isAwaitingReply: false,
  takesCustody: [],
  ...over,
})

const agents = [agent('Lead', 'App'), agent('SWE 1', 'App', { isAwaitingReply: true }), agent('Designer', 'Web'), agent('\u30ea\u30fc\u30c9', '\u30a6\u30a7\u30d6')]
const names = (list: readonly ShownAgent[]): string[] => list.map((one) => one.label)
const unit = (org: string, id: string): Choice => ({ key: unitKey(org, id), name: id, kind: 'unit' })
/** The app and web teams sit under one unit. */
const placeOf: PlaceOf = (one) => ({ above: one.team === 'app' || one.team === 'web' ? [{ id: 'product', label: 'Product' }] : [], also: [] })

describe('the agents whose name or team has the words', () => {
  it('are every agent, in their order, when nothing is typed', () => {
    expect(names(agentsNamed(agents, ''))).toEqual(names(agents))
    expect(names(agentsNamed(agents, '   '))).toEqual(names(agents))
  })

  it('match a name or the name of the team, in any case', () => {
    expect(names(agentsNamed(agents, 'sw'))).toEqual(['SWE 1'])
    expect(names(agentsNamed(agents, 'WEB'))).toEqual(['Designer'])
    expect(names(agentsNamed(agents, 'app'))).toEqual(['Lead', 'SWE 1'])
  })

  it('need every word typed, wherever they are in the name and the team', () => {
    expect(names(agentsNamed(agents, 'lead app'))).toEqual(['Lead'])
    expect(names(agentsNamed(agents, 'app designer'))).toEqual([])
  })

  it('read a full-width letter or space as the half-width one, and find Japanese names', () => {
    expect(names(agentsNamed(agents, '\uff2c\uff25\uff21\uff24\u3000\uff21\uff30\uff30'))).toEqual(['Lead'])
    expect(names(agentsNamed(agents, '\u30ea\u30fc\u30c9'))).toEqual(['\u30ea\u30fc\u30c9'])
    expect(names(agentsNamed(agents, '\u308a\u30fc\u3069'))).toEqual(['\u30ea\u30fc\u30c9'])
    expect(names(agentsNamed(agents, '\u30a6\u30a7\u30d6'))).toEqual(['\u30ea\u30fc\u30c9'])
  })
})

describe('the agents the choices take in', () => {
  it('are all of them when nothing is chosen', () => {
    expect(names(agentsIn(agents, [], placeOf))).toEqual(names(agents))
  })

  it('are those under any of the chosen lines: a unit takes in all under it', () => {
    expect(names(agentsIn(agents, [unit('acme', 'product')], placeOf))).toEqual(['Lead', 'SWE 1', 'Designer'])
    expect(names(agentsIn(agents, [unit('acme', 'web'), { key: agentKey(agents[1]!), name: 'SWE 1', kind: 'agent' }], placeOf))).toEqual(['SWE 1', 'Designer'])
  })

  it('tell the team of one org from the team of another, and take a whole org', () => {
    const two = [agent('Lead', 'App'), agent('Lead', 'App', { org: 'other' })]
    expect(agentsIn(two, [unit('other', 'app')])).toEqual([two[1]])
    expect(agentsIn(two, [{ key: orgKey('acme'), name: 'Acme', kind: 'org' }])).toEqual([two[0]])
  })

  it('are not narrowed by a choice that takes in no agent of the list', () => {
    expect(choicesInForce([unit('acme', 'gone')], agents, placeOf)).toEqual([])
    expect(choicesInForce([unit('acme', 'gone'), unit('acme', 'web')], agents, placeOf)).toEqual([unit('acme', 'web')])
  })
})

describe('the rows of the list', () => {
  const keptTo = (list: readonly ShownAgent[]) => agentsIn(list, [unit('acme', 'app')])
  const asked = { agents, isNodeSearch: true, query: 'x', last: undefined, keptTo }

  it('are what the node found, kept to the choices', () => {
    expect(names(shownOf({ ...asked, search: { status: 'found', answer: { agents: [agents[1]!, agents[2]!], unavailable: [] } } }))).toEqual(['SWE 1'])
  })

  it('stay as they were until the node answers', () => {
    expect(names(shownOf({ ...asked, search: { status: 'searching' }, last: [agents[0]!] }))).toEqual(['Lead'])
    expect(names(shownOf({ ...asked, search: { status: 'searching' } }))).toEqual(['Lead', 'SWE 1'])
  })

  it('are matched by name and team where the node does not search', () => {
    expect(names(shownOf({ ...asked, isNodeSearch: false, query: 'swe', search: { status: 'unsupported' } }))).toEqual(['SWE 1'])
  })
})

describe('what the head counts', () => {
  it('counts the agents given and those that wait for a reply', () => {
    expect(countsOf(agents)).toEqual({ agents: 4, waiting: 1 })
    expect(countsOf([])).toEqual({ agents: 0, waiting: 0 })
  })
})
