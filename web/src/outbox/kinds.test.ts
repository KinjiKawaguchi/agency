import type { ApiClient } from '../api/client'
import type { Envelope, Message, Signed } from '../api/clientApi'
import type { KeptDecision, KeptMessage } from './entry'
import { behaviorOf, KIND_BEHAVIORS } from './kinds'
import { ENTRY_KINDS } from './entry'

const envelope = { body: { id: 'e-1' }, signer: 'alice', signature: 'sig' } as unknown as Signed<Envelope>
const entry = (overrides: Partial<KeptDecision> = {}): KeptDecision => ({
  kind: 'answer', id: 'e-1', org: 'acme', team: 'app', itemKey: 'acme:app:r-1', itemTitle: 'Ship it?', text: 'Go.', draft: { text: 'Go.', choice: null }, envelope, createdAt: '2026-11-27T01:00:00Z', attempts: 0, phase: 'sending', ...overrides,
})

const signedMessage = { body: { id: 'm-1', org: 'acme', team: 'app', to: 'lead', text: 'Hello', account: 'alice', at: '2026-11-27T01:00:00Z' }, signer: 'alice', signature: 'sig' } as unknown as Signed<Message>
const message = (overrides: Partial<KeptMessage> = {}): KeptMessage => ({
  kind: 'message', id: 'm-1', org: 'acme', team: 'app', itemKey: 'message:acme:app:m-1', itemTitle: 'Message to Lead', text: 'Hello', draft: { text: 'Hello', choice: null }, signed: signedMessage, talkWith: 'lead', agentLabel: 'Lead', createdAt: '2026-11-27T01:00:00Z', attempts: 0, phase: 'sending', ...overrides,
})

describe('what differs between the kinds of kept entry', () => {
  it('has a row for every kind', () => {
    expect(Object.keys(KIND_BEHAVIORS).sort()).toEqual([...ENTRY_KINDS].sort())
  })

  it('gives an answer’s words back to the desk when it is discarded, a priority’s never, and a message’s to its conversation', () => {
    expect(behaviorOf(entry()).draftReturnsTo).toBe('desk')
    expect(behaviorOf(entry({ kind: 'priority' })).draftReturnsTo).toBe('none')
    expect(behaviorOf(message()).draftReturnsTo).toBe('conversation')
  })

  it('reads again what it changed once the node has taken one: the log, the team and the tickets for a decision, the conversations for a message', () => {
    expect(behaviorOf(entry()).invalidates()).toEqual([['decisions'], ['team'], ['tickets']])
    expect(behaviorOf(message()).invalidates()).toEqual([['conversations']])
  })

  it('sends a message to the node as it was signed, and has no words of its own for its refusals', async () => {
    const sent: unknown[] = []
    const api = { sendMessage: async (...args: unknown[]) => void sent.push(args) } as unknown as ApiClient
    await behaviorOf(message()).send(api, message())
    expect(sent).toEqual([['acme', 'app', { message: signedMessage }]])
    expect(behaviorOf(message()).refusalOf(403, 'not yours')).toBeUndefined()
  })

  it('gives a new ticket’s words back to nobody, reads the same again as a decision, and has words for its refusals of its own', () => {
    expect(behaviorOf(entry({ kind: 'ticket' })).draftReturnsTo).toBe('none')
    expect(behaviorOf(entry({ kind: 'ticket' })).invalidates()).toEqual([['decisions'], ['team'], ['tickets']])
    expect(behaviorOf(entry({ kind: 'ticket' })).refusalOf(403, 'only the owner')).toBe('owner')
    expect(behaviorOf(entry({ kind: 'ticket' })).refusalOf(404, 'no such place')).toBe('harness')
    expect(behaviorOf(entry({ kind: 'ticket' })).refusalOf(400, 'a newer decision')).toBeUndefined()
    expect(behaviorOf(entry({ kind: 'ticket' })).refusalOf(400, 'x', 'newerDecisionApplied')).toBeUndefined()
    expect(behaviorOf(entry({ kind: 'priority' })).refusalOf(400, 'x', 'newerDecisionApplied')).toBe('newer')
    expect(behaviorOf(entry({ kind: 'ticket' })).refusalOf(400, 'malformed title')).toBeUndefined()
  })

  it('has words for the refusals of a priority and for none of an answer', () => {
    expect(behaviorOf(entry({ kind: 'priority' })).refusalOf(403, 'only the owner')).toBe('owner')
    expect(behaviorOf(entry({ kind: 'answer' })).refusalOf(403, 'only the owner')).toBeUndefined()
  })

  it('sends the same signed envelope, with the notes the node keeps in its log, and leaves out those that are not there', async () => {
    const sent: unknown[] = []
    const api = { decideSigned: async (...args: unknown[]) => void sent.push(args) } as unknown as ApiClient
    await behaviorOf(entry({ title: 'Ship it?', choiceLabel: 'Yes' })).send(api, entry({ title: 'Ship it?', choiceLabel: 'Yes' }))
    await behaviorOf(entry()).send(api, entry())
    expect(sent).toEqual([['acme', 'app', { envelope, title: 'Ship it?', choiceLabel: 'Yes' }], ['acme', 'app', { envelope }]])
  })
})
