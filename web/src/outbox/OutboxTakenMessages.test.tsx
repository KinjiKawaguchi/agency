import { QueryClientProvider } from '@tanstack/react-query'
import { act, render, waitFor } from '@testing-library/react'
import { createApiClient } from '../api/client'
import type { Envelope, Message, Signed } from '../api/clientApi'
import { ApiProvider } from '../api/context'
import { createQueryClient } from '../api/queryClient'
import { createMockNode } from '../mock/node'
import type { KeptDecision, KeptMessage } from './entry'
import { OutboxProvider, useOutbox, type Outbox } from './OutboxProvider'

// The messages the node has taken are kept in memory until the conversation that holds them is read: a message stays where it was written, and what the node took of a decision is not kept this way.

const message = (id: string, overrides: Partial<KeptMessage> = {}): KeptMessage => ({
  kind: 'message', id, org: 'acme', team: 'app', itemKey: `message:acme:app:${id}`, itemTitle: 'Message to Lead', text: `Hello ${id}`, draft: { text: `Hello ${id}`, choice: null },
  signed: { body: { id, org: 'acme', team: 'app', to: 'lead', text: overrides.text ?? `Hello ${id}`, account: 'alice', at: new Date().toISOString() }, signer: 'alice', signature: 'sig' } as Signed<Message>,
  talkWith: 'lead', agentLabel: 'Lead', createdAt: new Date().toISOString(), attempts: 0, phase: 'sending', ...overrides,
})
const decision = (id: string): KeptDecision => ({
  kind: 'answer', id, org: 'acme', team: 'app', itemKey: `acme:app:${id}`, itemTitle: 'Ship it?', text: 'Go.', draft: { text: 'Go.', choice: null }, envelope: { body: { id, account: 'alice', at: new Date().toISOString(), payload: {} }, signer: 'alice', signature: 'sig' } as unknown as Signed<Envelope>, createdAt: '2026-11-27T01:00:00Z', attempts: 0, phase: 'sending',
})

const json = (body: unknown): Response => new Response(JSON.stringify(body), { status: 200, headers: { 'content-type': 'application/json' } })

/** The outbox alone, over a node that takes every message and decision. */
function overATakingNode() {
  const node = createMockNode()
  const current: { outbox: Outbox | undefined } = { outbox: undefined }
  const sent: string[] = []
  const client = createApiClient(async (request) => {
    if (request.method !== 'POST') return node.handle(request)
    sent.push(new URL(request.url, 'http://mock.local').pathname)
    return json({})
  })
  function Probe() {
    current.outbox = useOutbox()
    return null
  }
  render(
    <QueryClientProvider client={createQueryClient([])}>
      <ApiProvider client={client}>
        <OutboxProvider>
          <Probe />
        </OutboxProvider>
      </ApiProvider>
    </QueryClientProvider>,
  )
  const outbox = (): Outbox => current.outbox as Outbox
  return { outbox, sent }
}

beforeEach(() => window.localStorage.clear())

describe('the messages the node has taken', () => {
  it('are none before a message is sent', () => {
    expect(overATakingNode().outbox().takenMessages).toEqual([])
  })

  it('stay, as written and sending, once the node has taken them, and leave the kept ones', async () => {
    const { outbox, sent } = overATakingNode()
    act(() => outbox().enqueue(message('m-1', { attempts: 2, status: 503, reason: 'busy' })))
    await waitFor(() => expect(outbox().takenMessages).toHaveLength(1))
    expect(sent).toHaveLength(1)
    expect(outbox().entries).toEqual([])
    const [taken] = outbox().takenMessages
    expect(taken).toMatchObject({ id: 'm-1', text: 'Hello m-1', phase: 'sending', attempts: 2 })
    expect(taken).not.toHaveProperty('status')
    expect(taken).not.toHaveProperty('reason')
  })

  it('are kept in the order they were taken, and a message sent again takes the place of its first copy', async () => {
    const { outbox } = overATakingNode()
    act(() => outbox().enqueue(message('m-1')))
    await waitFor(() => expect(outbox().takenMessages.map((one) => one.id)).toEqual(['m-1']))
    act(() => outbox().enqueue(message('m-2')))
    await waitFor(() => expect(outbox().takenMessages.map((one) => one.id)).toEqual(['m-1', 'm-2']))
    act(() => outbox().enqueue(message('m-1', { text: 'Written again' })))
    await waitFor(() => expect(outbox().takenMessages.map((one) => one.id)).toEqual(['m-2', 'm-1']))
    expect(outbox().takenMessages.at(-1)?.text).toBe('Written again')
  })

  it('are not made of a decision the node took', async () => {
    const { outbox, sent } = overATakingNode()
    act(() => outbox().enqueue(decision('d-1')))
    await waitFor(() => expect(sent).toHaveLength(1))
    await waitFor(() => expect(outbox().entries).toEqual([]))
    expect(outbox().takenMessages).toEqual([])
  })

  it('go once the conversation holds them, the others stay, and naming none changes nothing', async () => {
    const { outbox } = overATakingNode()
    act(() => outbox().enqueue(message('m-1')))
    act(() => outbox().enqueue(message('m-2')))
    await waitFor(() => expect(outbox().takenMessages).toHaveLength(2))
    const before = outbox().takenMessages
    act(() => outbox().settle(['unknown']))
    expect(outbox().takenMessages).toBe(before)
    act(() => outbox().settle(['m-1']))
    expect(outbox().takenMessages.map((one) => one.id)).toEqual(['m-2'])
    act(() => outbox().settle(['m-2', 'm-1']))
    expect(outbox().takenMessages).toEqual([])
  })
})
