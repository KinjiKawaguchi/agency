import conversationSample from '../../../testdata/conversation.client.sample.json' with { type: 'json' }
import listSample from '../../../testdata/conversation-list.sample.json' with { type: 'json' }
import { readConversation, readConversationList, readUnread } from './conversationAnswers'

type Raw = Record<string, unknown>
const list = (): { agents: Raw[]; unavailable: Raw[] } & Raw => structuredClone(listSample) as unknown as { agents: Raw[]; unavailable: Raw[] } & Raw
const conversation = (): { entries: Raw[] } & Raw => structuredClone(conversationSample) as unknown as { entries: Raw[] } & Raw

describe('what a node can say about delivery and the first new reply', () => {
  it('reads a known state only for a last message', () => {
    const last = (kind: string, state?: unknown) => readConversationList({
      agents: [{ ...listSample.agents[0], last: { kind, state, at: '2026-11-29T12:01:30Z' } }], unavailable: [],
    }).agents[0]?.last
    for (const state of ['expired', 'refused', 'queued', 'delivered']) expect(last('message', state)?.state).toBe(state)
    expect(last('message')).not.toHaveProperty('state')
    expect(last('message', 'later')).not.toHaveProperty('state')
    expect(last('reply', 'expired')).not.toHaveProperty('state')
  })

  it('distinguishes a missing count from zero, and accepts only ids of replies or held replies in the answer', () => {
    const entries = [
      { kind: 'message', id: 'm', at: 'a', state: 'delivered', text: 'hello' },
      { kind: 'reply', id: 'r', at: 'b', inReplyTo: ['m'], text: 'hi' },
      { kind: 'held', id: 'h', at: 'c', inReplyTo: ['m'] },
    ]
    const read = (unread?: unknown, firstUnread?: unknown) => readConversation({ ...conversationSample, entries, unread, firstUnread })
    expect(read()).not.toHaveProperty('unread')
    expect(read(0)).toHaveProperty('unread', 0)
    for (const id of ['r', 'h']) expect(read(7, id)).toMatchObject({ unread: 7, firstUnread: id })
    for (const count of [undefined, -1, 0, '1', 0.5]) expect(read(count, 'r')).not.toHaveProperty('firstUnread')
    for (const id of [undefined, 'm', 1, 'missing']) expect(read(1, id)).not.toHaveProperty('firstUnread')
  })

  it('reads agentGone only on a refused message', () => {
    const read = (state: string, code?: unknown) => readConversation({
      ...conversationSample, entries: [{ kind: 'message', state, code, id: 'm', at: 'a', text: 'hello' }],
    }).entries[0]
    expect(read('refused', 'agentGone')).toHaveProperty('code', 'agentGone')
    expect(read('expired', 'agentGone')).not.toHaveProperty('code')
    for (const code of [undefined, 'teamGone', 'messageNotAllowed', 'later', {}]) expect(read('refused', code)).not.toHaveProperty('code')
  })
})

describe('the list of agents one can talk to', () => {
  it('reads the node’s sample as it is, with no custody for the team that takes none', () => {
    const read = readConversationList(listSample)
    expect(read.agents.map((one) => one.takesCustody)).toEqual([['hardware'], ['hardware', 'browser'], []])
    expect({ ...read, agents: read.agents.map(({ takesCustody: _custody, ...rest }) => rest) }).toEqual({
      ...listSample,
      agents: listSample.agents.map(({ takesCustody: _custody, ...rest }) => rest),
    })
  })

  it('leaves out a custody it does not know, keeps the rest in the order of their rank, and takes a field left out as none', () => {
    const answer = list()
    answer.agents[0] = { ...answer.agents[0], takesCustody: ['file', 'quantum', 'hardware'] }
    expect(readConversationList(answer).agents[0]?.takesCustody).toEqual(['hardware', 'file'])
    expect(readConversationList(answer).agents[2]?.takesCustody).toEqual([])
    answer.agents[0] = { ...answer.agents[0], takesCustody: 'hardware' }
    expect(() => readConversationList(answer)).toThrow()
  })

  it('reads the last line of a row as the node gave it, made printable, and has none for a row without it', () => {
    const read = readConversationList(listSample)
    expect(read.agents[0]?.last?.text).toBe('Done: the fix is in the next build.')
    const answer = list()
    answer.agents[0] = { ...answer.agents[0], last: { at: '2026-11-29T12:01:30Z', kind: 'reply' } }
    expect(readConversationList(answer).agents[0]?.last).toEqual({ at: '2026-11-29T12:01:30Z', kind: 'reply' })
    answer.agents[0] = { ...answer.agents[0], last: { at: '2026-11-29T12:01:30Z', kind: 'reply', text: 'safe\u202eevil' } }
    expect(readConversationList(answer).agents[0]?.last?.text).not.toContain('\u202e')
    answer.agents[0] = { ...answer.agents[0], last: { at: '2026-11-29T12:01:30Z', kind: 'reply', text: 5 } }
    expect(() => readConversationList(answer)).toThrow()
  })

  it('leaves out a state it does not know and never makes one up', () => {
    const answer = list()
    answer.agents[0] = { ...answer.agents[0], state: 'napping' }
    const read = readConversationList(answer)
    expect(read.agents[0]).not.toHaveProperty('state')
    expect(read.agents[2]).not.toHaveProperty('state')
  })

  it('reads a reply held back as held, with no line, so that the row does not read as a conversation never had', () => {
    const answer = list()
    answer.agents[0] = { ...answer.agents[0], last: { at: '2026-11-29T12:01:30Z', kind: 'held' } }
    expect(readConversationList(answer).agents[0]?.last).toEqual({ at: '2026-11-29T12:01:30Z', kind: 'held' })
  })

  it('keeps the time of a last entry of a kind it does not know, with no line, and keeps the agent', () => {
    const answer = list()
    answer.agents[0] = { ...answer.agents[0], last: { at: '2026-11-29T12:01:30Z', kind: 'call', text: 'words' } }
    const read = readConversationList(answer)
    expect(read.agents[0]?.last).toEqual({ at: '2026-11-29T12:01:30Z', kind: 'unknown' })
    expect(read.agents).toHaveLength(3)
  })

  it('leaves out an agent whose target a path could resolve or that does not fit its rule, and keeps the others', () => {
    const answer = list()
    const bad = ['..', '.', 'a.b', 'a/b', '-a', '_a', '', 'a'.repeat(121), 'a b']
    answer.agents.push(...bad.map((talkWith, index) => ({ ...answer.agents[0], talkWith: talkWith, label: `Bad ${index}` })))
    const read = readConversationList(answer)
    expect(read.agents.map((one) => one.talkWith)).toEqual(['lead', 'swe-1', 'designer'])
    expect(readConversationList({ ...answer, agents: [{ ...answer.agents[0], talkWith: 'a'.repeat(120) }] }).agents).toHaveLength(1)
  })

  it('makes a label printable', () => {
    const answer = list()
    answer.agents[0] = { ...answer.agents[0], label: `Le${String.fromCharCode(0x202e)}ad` }
    expect(readConversationList(answer).agents[0]?.label).toBe('Le?ad')
  })

  it('refuses an answer that is not one: no list of teams the node could not read, or an agent with no label', () => {
    const { unavailable: _unavailable, ...noUnavailable } = list()
    expect(() => readConversationList(noUnavailable)).toThrow('unavailable teams')
    const noLabel = list()
    noLabel.agents[1] = { ...noLabel.agents[1], label: '' }
    expect(() => readConversationList(noLabel)).toThrow('agent label')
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

  it('keeps what a message waits for only while it is queued, and keeps the message when it cannot be said', () => {
    const waitsOn = { part: 'agent', since: '2026-11-29T12:04:30Z' }
    const message = { kind: 'message', id: '0123456789abcdef0123456789abcdef', at: '2026-11-29T12:05:00Z', text: 'Hello' }
    const first = (extra: Record<string, unknown>) => readConversation({ ...conversation(), entries: [{ ...message, ...extra }] }).entries[0]
    expect(first({ state: 'queued', waitsOn })).toEqual({ ...message, state: 'queued', waitsOn })
    expect(first({ state: 'queued', waitsOn: { ...waitsOn, part: 'satellite' } })).toEqual({ ...message, state: 'queued' })
    expect(first({ state: 'delivered', waitsOn })).toEqual({ ...message, state: 'delivered' })
  })

  it('keeps a reply the agent wrote again after a held one, and takes anything but true as none, keeping the thread', () => {
    const reply = { kind: 'reply', id: 'c-1', at: '2026-11-29T12:01:30Z', text: 'Again.', inReplyTo: [] }
    const entriesOf = (extra: Record<string, unknown>) => readConversation({ ...conversation(), entries: [{ ...reply, ...extra }, { kind: 'held', id: 'c-2', at: '2026-11-29T12:02:00Z', inReplyTo: [] }] }).entries
    expect(entriesOf({ isWrittenAgain: true })[0]).toMatchObject({ kind: 'reply', isWrittenAgain: true })
    for (const given of [{}, { isWrittenAgain: false }, { isWrittenAgain: 'yes' }, { isWrittenAgain: 1 }, { isWrittenAgain: null }, { isWrittenAgain: [true] }]) {
      const entries = entriesOf(given)
      expect(entries, JSON.stringify(given)).toHaveLength(2)
      expect(entries[0], JSON.stringify(given)).toMatchObject({ kind: 'reply', text: 'Again.' })
      expect(entries[0], JSON.stringify(given)).not.toHaveProperty('isWrittenAgain')
    }
    expect(entriesOf({ isWrittenAgain: true })[1]).not.toHaveProperty('isWrittenAgain')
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

  it('refuses a conversation whose target a path could resolve or that does not fit its rule', () => {
    for (const talkWith of ['..', '.', 'a.b', 'a/b', '-a', '', 'a'.repeat(121)]) {
      expect(() => readConversation({ ...conversation(), talkWith }), talkWith).toThrow('agent target')
    }
    expect(readConversation({ ...conversation(), talkWith: 'swe-1_b' })).toMatchObject({ talkWith: 'swe-1_b' })
  })

  it('refuses an entry with no id or time, and an answer that does not say whether it awaits a reply', () => {
    const noId = conversation()
    noId.entries[0] = { ...noId.entries[0], id: '' }
    expect(() => readConversation(noId)).toThrow('entry id')
    const { isAwaitingReply: _isAwaitingReply, ...noFlag } = conversation()
    expect(() => readConversation(noFlag)).toThrow('conversation awaiting a reply')
  })
})

describe('the count of replies not read, and the hit of a search, in a row of the list', () => {
  it('reads the count the node gives, 0 included, and leaves it out when the node gives none or something that is not a count', () => {
    const answer = list()
    answer.agents[0] = { ...answer.agents[0], unread: 3 }
    answer.agents[1] = { ...answer.agents[1], unread: 0 }
    answer.agents[2] = { ...answer.agents[2], unread: -1 }
    const read = readConversationList(answer)
    expect(read.agents[0]?.unread).toBe(3)
    expect(read.agents[1]?.unread).toBe(0)
    // Never 0 in the place of what the node did not give.
    expect(read.agents[2]).not.toHaveProperty('unread')
    for (const bad of [1.5, '2', null, Number.NaN]) {
      answer.agents[0] = { ...answer.agents[0], unread: bad }
      expect(readConversationList(answer).agents[0], String(bad)).not.toHaveProperty('unread')
    }
    expect(readConversationList(listSample).agents[0]).not.toHaveProperty('unread')
  })

  it('reads the hit of a search, with its line made printable, and leaves one that lacks a part out', () => {
    const answer = list()
    const hit = { id: 'c-0002', at: '2026-11-29T12:01:30Z', kind: 'reply', text: `in review ${String.fromCodePoint(0x202e)}(app#12)` }
    answer.agents[0] = { ...answer.agents[0], hit }
    const read = readConversationList(answer).agents[0]?.hit
    expect(read).toMatchObject({ id: 'c-0002', at: '2026-11-29T12:01:30Z', kind: 'reply' })
    expect(read?.text).not.toContain(String.fromCodePoint(0x202e))
    // The owner's own message is a hit too, of kind message.
    answer.agents[0] = { ...answer.agents[0], hit: { ...hit, kind: 'message' } }
    expect(readConversationList(answer).agents[0]?.hit).toMatchObject({ id: 'c-0002', kind: 'message' })
    for (const bad of [{ ...hit, id: '' }, { ...hit, at: undefined }, { ...hit, kind: 'held' }, { ...hit, text: 4 }, 'x', null]) {
      answer.agents[0] = { ...answer.agents[0], hit: bad }
      expect(readConversationList(answer).agents[0], JSON.stringify(bad)).not.toHaveProperty('hit')
    }
  })

  it('reads the answer to a read mark as a count, and refuses one that is not', () => {
    expect(readUnread({ unread: 0 })).toBe(0)
    expect(readUnread({ unread: 4 })).toBe(4)
    for (const bad of [{}, { unread: -1 }, { unread: 1.5 }, { unread: '2' }, null, []]) expect(() => readUnread(bad), JSON.stringify(bad)).toThrow()
  })
})
