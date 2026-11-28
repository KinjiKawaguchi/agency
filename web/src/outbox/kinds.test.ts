import type { ApiClient } from '../api/client'
import type { Envelope, Signed } from '../api/clientApi'
import type { OutboxEntry } from './entry'
import { behaviorOf, KIND_BEHAVIORS } from './kinds'
import { ENTRY_KINDS } from './entry'

const envelope = { body: { id: 'e-1' }, signer: 'alice', signature: 'sig' } as unknown as Signed<Envelope>
const entry = (overrides: Partial<OutboxEntry> = {}): OutboxEntry => ({
  kind: 'answer', id: 'e-1', org: 'acme', team: 'app', itemKey: 'acme:app:r-1', itemTitle: 'Ship it?', text: 'Go.', draft: { text: 'Go.', choice: null }, envelope, createdAt: '2026-11-27T01:00:00Z', attempts: 0, phase: 'sending', ...overrides,
})

describe('what differs between the kinds of kept entry', () => {
  it('has a row for every kind', () => {
    expect(Object.keys(KIND_BEHAVIORS).sort()).toEqual([...ENTRY_KINDS].sort())
  })

  it('gives an answer’s words back to the desk when it is discarded, and a priority’s never', () => {
    expect(behaviorOf(entry()).givesDraftBack).toBe(true)
    expect(behaviorOf(entry({ kind: 'priority' })).givesDraftBack).toBe(false)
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
