import conversationSample from '../../../testdata/conversation.client.sample.json' with { type: 'json' }
import listSample from '../../../testdata/conversation-list.sample.json' with { type: 'json' }
import { readConversation, readConversationList } from './conversationAnswers'

type Raw = Record<string, unknown>
const list = (): { agents: Raw[]; unavailable: Raw[] } & Raw => structuredClone(listSample) as unknown as { agents: Raw[]; unavailable: Raw[] } & Raw
const conversation = (): { entries: Raw[] } & Raw => structuredClone(conversationSample) as unknown as { entries: Raw[] } & Raw

describe('the list of agents one can talk to', () => {
  it('reads the node’s sample as it is', () => {
    expect(readConversationList(listSample)).toEqual(listSample)
  })

  it('leaves out a state it does not know and never makes one up', () => {
    const answer = list()
    answer.agents[0] = { ...answer.agents[0], state: 'napping' }
    const read = readConversationList(answer)
    expect(read.agents[0]).not.toHaveProperty('state')
    expect(read.agents[2]).not.toHaveProperty('state')
  })

  it('leaves out the last entry of a kind it does not know, and keeps the agent', () => {
    const answer = list()
    answer.agents[0] = { ...answer.agents[0], last: { at: '2026-11-29T12:01:30Z', kind: 'call' } }
    const read = readConversationList(answer)
    expect(read.agents[0]).not.toHaveProperty('last')
    expect(read.agents).toHaveLength(3)
  })

  it('makes a label printable', () => {
    const answer = list()
    answer.agents[0] = { ...answer.agents[0], label: `Le${String.fromCharCode(0x202e)}ad` }
    expect(readConversationList(answer).agents[0]?.label).toBe('Le?ad')
  })

  it('refuses an answer that is not one: no list of teams the node could not read, or an agent with no target', () => {
    const { unavailable: _unavailable, ...noUnavailable } = list()
    expect(() => readConversationList(noUnavailable)).toThrow('unavailable teams')
    const noTarget = list()
    noTarget.agents[1] = { ...noTarget.agents[1], talkWith: '' }
    expect(() => readConversationList(noTarget)).toThrow('agent target')
    expect(() => readConversationList(null)).toThrow('answer')
  })
})

describe('one conversation', () => {
  it('reads the node’s sample as it is', () => {
    expect(readConversation(conversationSample)).toEqual(conversationSample)
  })

  it('has no read time until the node has one, and says so', () => {
    const { readAt: _readAt, ...answer } = conversation()
    expect(readConversation(answer)).not.toHaveProperty('readAt')
  })

  it('reads a state of a message it does not know as unknown, and leaves out an entry of a kind it does not know', () => {
    const answer = conversation()
    answer.entries[0] = { ...answer.entries[0], state: 'teleported' }
    answer.entries.push({ kind: 'voice', id: 'v-1', at: '2026-11-29T12:10:00Z' })
    const read = readConversation(answer)
    expect(read.entries[0]).toMatchObject({ kind: 'message', state: 'unknown' })
    expect(read.entries).toHaveLength(conversationSample.entries.length)
  })

  it('makes every text printable but keeps its line breaks', () => {
    const answer = conversation()
    const rlo = String.fromCharCode(0x202e)
    // The entries are found by what they are, not by where the sample puts them.
    const at = (kind: string, id?: string): number => answer.entries.findIndex((entry) => entry.kind === kind && (id === undefined || entry.id === id))
    const delivered = at('message', 'a0b1c2d3e4f5061728394a5b6c7d8e9f')
    const reply = at('reply')
    const refused = at('message', '00112233445566778899aabbccddeeff')
    answer.entries[delivered] = { ...answer.entries[delivered], text: `Where${rlo} are we?` }
    answer.entries[reply] = { ...answer.entries[reply], text: `one${rlo}\ntwo` }
    answer.entries[refused] = { ...answer.entries[refused], reason: `no${rlo}pe` }
    const read = readConversation(answer)
    expect(read.entries[delivered]).toMatchObject({ text: 'Where? are we?' })
    expect(read.entries[reply]).toMatchObject({ text: 'one?\ntwo' })
    expect(read.entries[refused]).toMatchObject({ reason: 'no?pe' })
  })

  it('refuses an entry with no id or time, and an answer that does not say whether it awaits a reply', () => {
    const noId = conversation()
    noId.entries[0] = { ...noId.entries[0], id: '' }
    expect(() => readConversation(noId)).toThrow('entry id')
    const { isAwaitingReply: _isAwaitingReply, ...noFlag } = conversation()
    expect(() => readConversation(noFlag)).toThrow('conversation awaiting a reply')
  })
})
