import type { Envelope, Message, Signed } from '../api/clientApi'
import type { KeptDecision, KeptMessage } from './entry'
import { loadOutbox, OUTBOX_STORAGE_KEY, saveOutbox } from './storage'

const envelope = { body: { id: 'e-1' }, signer: 'alice', signature: 'sig' } as unknown as Signed<Envelope>
const entry = (overrides: Partial<KeptDecision> = {}): KeptDecision => ({
  kind: 'answer', id: 'e-1', org: 'acme', team: 'app', itemKey: 'acme:app:r-1', itemTitle: 'Ship it?', text: 'Go.', draft: { text: 'Go.', choice: 'a' }, envelope, createdAt: '2026-11-27T01:00:00Z', attempts: 0, phase: 'sending', ...overrides,
})
const memory = () => {
  const held = new Map<string, string>()
  return { held, getItem: (key: string) => held.get(key) ?? null, setItem: (key: string, value: string) => void held.set(key, value), removeItem: (key: string) => void held.delete(key) }
}

const signedMessage = { body: { id: 'm-1', org: 'acme', team: 'app', to: 'lead', text: 'Hello', account: 'alice', at: '2026-11-27T01:00:00Z' }, signer: 'laptop', signature: 'sig' } as unknown as Signed<Message>
const message = (overrides: Partial<KeptMessage> = {}): KeptMessage => ({
  kind: 'message', id: 'm-1', org: 'acme', team: 'app', itemKey: 'message:acme:app:m-1', itemTitle: 'Message to Lead', text: 'Hello', draft: { text: 'Hello', choice: null }, signed: signedMessage, talkWith: 'lead', agentLabel: 'Lead', createdAt: '2026-11-27T01:00:00Z', attempts: 0, phase: 'sending', ...overrides,
})

describe('the messages kept in the browser', () => {
  it('are read back as they were kept, beside the decisions, in their order', () => {
    const storage = memory()
    saveOutbox([entry(), message()], storage)
    expect(loadOutbox(storage).map((one) => [one.id, one.kind])).toEqual([['e-1', 'answer'], ['m-1', 'message']])
  })

  it('keep the mark of a message that the home node did not take in the hour, and read an entry kept without one as having none', () => {
    const marked = memory()
    saveOutbox([message({ phase: 'failed', isUnreachable: true })], marked)
    expect(loadOutbox(marked)[0]).toMatchObject({ id: 'm-1', phase: 'failed', isUnreachable: true })
    const unmarked = memory()
    saveOutbox([message({ phase: 'failed' })], unmarked)
    expect(loadOutbox(unmarked)[0]).not.toHaveProperty('isUnreachable')
  })

  it('leave out a message whose stored words are not the signed words, so that what is shown is what was signed', () => {
    const storage = memory()
    storage.held.set(OUTBOX_STORAGE_KEY, JSON.stringify([message(), message({ text: 'Delete the branches', draft: { text: 'Delete the branches', choice: null } })]))
    expect(loadOutbox(storage).map((one) => one.text)).toEqual(['Hello'])
  })

  it('leave out a message whose signed document is not the entry’s own: another id, org, team or agent, or no signature', () => {
    const storage = memory()
    const other = (body: Record<string, unknown>) => message({ signed: { ...signedMessage, body: { ...signedMessage.body, ...body } } as unknown as Signed<Message> })
    storage.held.set(OUTBOX_STORAGE_KEY, JSON.stringify([message(), other({ id: 'm-2' }), other({ org: 'other' }), other({ team: 'other' }), other({ to: 'swe-1' }), message({ signed: { ...signedMessage, signature: undefined } as unknown as Signed<Message> }), { ...message(), signed: undefined }, { ...message(), talkWith: '' }]))
    expect(loadOutbox(storage).map((one) => one.id)).toEqual(['m-1'])
  })

  it('leave out a decision that says it is a message, and a message that holds an envelope: what is kept is what its kind says', () => {
    const storage = memory()
    storage.held.set(OUTBOX_STORAGE_KEY, JSON.stringify([entry({ id: 'e-1' }), { ...entry({ id: 'e-2' }), kind: 'message' }, { ...message(), envelope, signed: undefined }]))
    expect(loadOutbox(storage).map((one) => one.id)).toEqual(['e-1'])
  })

  it('keep a new ticket, and leave out a decision whose kind says a ticket while its envelope does not', () => {
    const storage = memory()
    const made = { ...envelope, body: { ...envelope.body, id: 'e-4', kind: 'createTicket' } } as unknown as Signed<Envelope>
    const answer = { ...envelope, body: { ...envelope.body, id: 'e-5', kind: 'answer' } } as unknown as Signed<Envelope>
    storage.held.set(OUTBOX_STORAGE_KEY, JSON.stringify([entry({ id: 'e-4', kind: 'ticket', envelope: made }), entry({ id: 'e-5', kind: 'ticket', envelope: answer }), entry({ id: 'e-4', kind: 'answer', envelope: made })]))
    expect(loadOutbox(storage).map((one) => [one.id, one.kind])).toEqual([['e-4', 'ticket']])
  })

  it('leave out a decision whose kind disagrees with its envelope: an answer holding a prioritize, a priority holding an answer', () => {
    const storage = memory()
    const prioritize = { ...envelope, body: { id: 'e-2', kind: 'prioritize' } } as unknown as Signed<Envelope>
    const answer = { ...envelope, body: { id: 'e-3', kind: 'answer' } } as unknown as Signed<Envelope>
    storage.held.set(OUTBOX_STORAGE_KEY, JSON.stringify([entry({ id: 'e-2', kind: 'answer', envelope: prioritize }), entry({ id: 'e-3', kind: 'priority', envelope: answer }), entry({ id: 'e-2', kind: 'priority', envelope: prioritize })]))
    expect(loadOutbox(storage).map((one) => [one.id, one.kind])).toEqual([['e-2', 'priority']])
  })
})

describe('the decisions kept in the browser', () => {
  it('are read back as they were kept, in their order', () => {
    const storage = memory()
    saveOutbox([entry({ id: 'e-1' }), entry({ id: 'e-2', envelope: { ...envelope, body: { id: 'e-2' } } as unknown as Signed<Envelope>, phase: 'failed', reason: 'refused' })], storage)
    expect(loadOutbox(storage).map((one) => [one.id, one.phase])).toEqual([['e-1', 'sending'], ['e-2', 'failed']])
  })

  it('give an entry kept without a kind the kind its envelope names, and keep the kind of one whose envelope agrees', () => {
    const storage = memory()
    const { kind: _kind, ...withoutKind } = entry({ id: 'e-1' })
    const prioritize = { ...envelope, body: { id: 'e-2', kind: 'prioritize' } } as unknown as Signed<Envelope>
    const { kind: _other, ...priorityWithoutKind } = entry({ id: 'e-2', envelope: prioritize })
    storage.held.set(OUTBOX_STORAGE_KEY, JSON.stringify([withoutKind, priorityWithoutKind, entry({ id: 'e-2', kind: 'priority', envelope: prioritize })]))
    expect(loadOutbox(storage).map((one) => [one.id, one.kind])).toEqual([['e-1', 'answer'], ['e-2', 'priority'], ['e-2', 'priority']])
  })

  it('leave out an entry of a kind this page does not know', () => {
    const storage = memory()
    const second = { ...envelope, body: { id: 'e-2' } } as unknown as Signed<Envelope>
    storage.held.set(OUTBOX_STORAGE_KEY, JSON.stringify([entry({ id: 'e-1' }), { ...entry({ id: 'e-2', envelope: second }), kind: 'telegram' }, entry({ id: 'e-2', envelope: second })]))
    expect(loadOutbox(storage).map((one) => [one.id, one.kind])).toEqual([['e-1', 'answer'], ['e-2', 'answer']])
  })

  it('leave nothing behind when there are none', () => {
    const storage = memory()
    saveOutbox([entry()], storage)
    saveOutbox([], storage)
    expect(storage.held.has(OUTBOX_STORAGE_KEY)).toBe(false)
  })

  it('leave out an entry that is not one, and keep the others, never repairing it', () => {
    const storage = memory()
    const wrongId = { ...entry({ id: 'e-3' }) }
    storage.held.set(OUTBOX_STORAGE_KEY, JSON.stringify([entry(), { id: 'x' }, 7, null, { ...entry({ id: 'e-4' }), phase: 'lost' }, { ...entry(), envelope: undefined }, wrongId, { ...entry(), draft: { text: 1, choice: null } }]))
    expect(loadOutbox(storage).map((one) => one.id)).toEqual(['e-1'])
  })

  it('are none when the storage is empty, says something that is not a list, or cannot be read', () => {
    const storage = memory()
    expect(loadOutbox(storage)).toEqual([])
    storage.held.set(OUTBOX_STORAGE_KEY, '{"a":1}')
    expect(loadOutbox(storage)).toEqual([])
    storage.held.set(OUTBOX_STORAGE_KEY, 'not json')
    expect(loadOutbox(storage)).toEqual([])
    expect(loadOutbox({ getItem: () => { throw new Error('denied') } })).toEqual([])
    expect(loadOutbox(undefined)).toBeDefined()
  })

  it('are kept in memory only, without an error, when the storage refuses', () => {
    expect(() => saveOutbox([entry()], { setItem: () => { throw new Error('full') }, removeItem: () => undefined })).not.toThrow()
  })
})
