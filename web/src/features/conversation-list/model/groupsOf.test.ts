import type { ShownAgent } from '@/api/conversationAnswers'
import { groupsOf } from './groupsOf'

const agent = (label: string, over: Partial<ShownAgent> = {}): ShownAgent => ({ org: 'acme', team: 'app', teamLabel: 'App', talkWith: label.toLowerCase(), label, isAwaitingReply: false, takesCustody: [], ...over })
const entry = { at: '2026-11-29T12:00:00Z', kind: 'reply', text: 'Done.' } as const
const shown = (...agents: ShownAgent[]) => groupsOf(agents).map((group) => [group.kind, group.agents.map((one) => one.label)])

describe('the groups of the list of agents', () => {
  it('puts the agents one has written with first, each group in the order given', () => {
    expect(shown(agent('Designer'), agent('Lead', { last: entry }), agent('Writer'), agent('SWE 1', { last: entry }))).toEqual([
      ['recent', ['Lead', 'SWE 1']],
      ['others', ['Designer', 'Writer']],
    ])
  })

  it('leaves out a group with no agent', () => {
    expect(shown(agent('Lead', { last: entry }))).toEqual([['recent', ['Lead']]])
    expect(shown(agent('Designer'))).toEqual([['others', ['Designer']]])
    expect(shown()).toEqual([])
  })

  it('counts an entry a search found as a conversation', () => {
    expect(shown(agent('Lead', { hit: { ...entry, id: '1' } }))).toEqual([['recent', ['Lead']]])
  })
})
