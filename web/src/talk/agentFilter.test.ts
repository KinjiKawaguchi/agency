import type { ShownAgent } from '../api/conversationAnswers'
import { NO_FILTER, countsOf, filterAgents, teamChoices, teamKeyOf } from './agentFilter'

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

const agents = [agent('Lead', 'App'), agent('SWE 1', 'App', { isAwaitingReply: true }), agent('Designer', 'Web'), agent('リード', 'ウェブ')]
const names = (list: readonly ShownAgent[]): string[] => list.map((one) => one.label)

describe('filtering the agents of the talk list', () => {
  it('leaves every agent, in their order, when nothing is typed or chosen', () => {
    expect(names(filterAgents(agents, NO_FILTER))).toEqual(['Lead', 'SWE 1', 'Designer', 'リード'])
    expect(names(filterAgents(agents, { query: '   ', teams: new Set() }))).toEqual(['Lead', 'SWE 1', 'Designer', 'リード'])
  })

  it('matches a name or the name of the team, in any case', () => {
    expect(names(filterAgents(agents, { query: 'sw', teams: new Set() }))).toEqual(['SWE 1'])
    expect(names(filterAgents(agents, { query: 'WEB', teams: new Set() }))).toEqual(['Designer'])
    expect(names(filterAgents(agents, { query: 'app', teams: new Set() }))).toEqual(['Lead', 'SWE 1'])
  })

  it('needs every word typed, wherever they are in the name and the team', () => {
    expect(names(filterAgents(agents, { query: 'lead app', teams: new Set() }))).toEqual(['Lead'])
    expect(names(filterAgents(agents, { query: 'app designer', teams: new Set() }))).toEqual([])
  })

  it('reads a full-width letter or space as the half-width one, and finds Japanese names', () => {
    expect(names(filterAgents(agents, { query: 'ＬＥＡＤ　ＡＰＰ', teams: new Set() }))).toEqual(['Lead'])
    expect(names(filterAgents(agents, { query: 'リード', teams: new Set() }))).toEqual(['リード'])
    expect(names(filterAgents(agents, { query: 'りーど', teams: new Set() }))).toEqual(['リード'])
    expect(names(filterAgents(agents, { query: 'ウェブ', teams: new Set() }))).toEqual(['リード'])
  })

  it('keeps only the chosen teams, and both a team and a word must hold', () => {
    expect(names(filterAgents(agents, { query: '', teams: new Set(['acme/web']) }))).toEqual(['Designer'])
    expect(names(filterAgents(agents, { query: 'swe', teams: new Set(['acme/app', 'acme/web']) }))).toEqual(['SWE 1'])
    expect(names(filterAgents(agents, { query: 'designer', teams: new Set(['acme/app']) }))).toEqual([])
  })

  it('is not narrowed by a chosen team that no agent of the list is in, and by the others that are', () => {
    expect(names(filterAgents(agents, { query: '', teams: new Set(['acme/gone']) }))).toEqual(['Lead', 'SWE 1', 'Designer', 'リード'])
    expect(names(filterAgents(agents, { query: '', teams: new Set(['acme/gone', 'acme/web']) }))).toEqual(['Designer'])
    expect(names(filterAgents(agents, { query: 'lead', teams: new Set(['acme/gone']) }))).toEqual(['Lead'])
  })

  it('tells a team of one org from the team of another org by its key', () => {
    const two = [agent('Lead', 'App'), agent('Lead', 'App', { org: 'other' })]
    expect(names(filterAgents(two, { query: '', teams: new Set(['other/app']) }))).toHaveLength(1)
    expect(teamKeyOf(two[1] as ShownAgent)).toBe('other/app')
  })
})

describe('the team choices of the talk list', () => {
  it('lists each team once, in the order the agents first show it', () => {
    expect(teamChoices(agents)).toEqual([
      { key: 'acme/app', label: 'App' },
      { key: 'acme/web', label: 'Web' },
      { key: 'acme/ウェブ', label: 'ウェブ' },
    ])
  })

  it('names the org of a team whose label another team has', () => {
    const labels = teamChoices([agent('Lead', 'App'), agent('Lead', 'App', { org: 'other' }), agent('Designer', 'Web')]).map((choice) => choice.label)
    expect(labels).toEqual(['App (acme)', 'App (other)', 'Web'])
  })
})

describe('what the head counts', () => {
  it('counts the agents given and those that wait for a reply', () => {
    expect(countsOf(agents)).toEqual({ agents: 4, waiting: 1 })
    expect(countsOf([])).toEqual({ agents: 0, waiting: 0 })
    expect(countsOf(filterAgents(agents, { query: 'designer', teams: new Set() }))).toEqual({ agents: 1, waiting: 0 })
  })
})
