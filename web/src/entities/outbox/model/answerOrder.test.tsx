/** The answers to one request are sent in the order written, so that the node has a comment before the decision after it (spec/answer-order). */
import { QueryClientProvider } from '@tanstack/react-query'
import { act, render, waitFor } from '@testing-library/react'
import { createApiClient } from '@/api/client'
import type { Envelope, Signed } from '@/api/clientApi'
import { ApiProvider } from '@/api/context'
import { meQuery } from '@/api/queries'
import { createQueryClient } from '@/api/queryClient'
import { createMockNode } from '@/mock/node'
import { dueEntries, nextDueAt, type KeptDecision } from './entry'
import { OutboxProvider, useOutbox, type Outbox } from './OutboxProvider'
import { loadOutbox, saveOutbox } from './storage'

const NOW = Date.parse('2026-11-27T01:00:00Z')

const answer = (id: string, overrides: Partial<KeptDecision> = {}): KeptDecision => ({
  kind: 'answer', id, org: 'acme', team: 'app', itemKey: 'acme:app:r-1', itemTitle: 'Ship it?', text: 'Go.', draft: { text: 'Go.', choice: null }, envelope: { body: { id, account: 'alice', at: new Date().toISOString(), payload: {} }, signer: 'alice', signature: 'sig' } as unknown as Signed<Envelope>, createdAt: '2026-11-27T01:00:00Z', attempts: 0, phase: 'sending', ...overrides,
})

const due = (entries: KeptDecision[], inFlight: string[] = []): string[] => dueEntries(entries, new Set(inFlight), NOW).map((one) => one.id)

describe('an answer behind an earlier one on the same request', () => {
  it('waits while the earlier one is under way or waits for its next try', () => {
    expect(due([answer('a'), answer('b')])).toEqual(['a'])
    expect(due([answer('a'), answer('b')], ['a'])).toEqual([])
    expect(due([answer('a', { phase: 'retrying', nextAt: '2026-11-27T01:00:05Z' }), answer('b')])).toEqual([])
  })

  it('goes once the earlier one stopped: a refused one holds nothing', () => {
    expect(due([answer('a', { phase: 'failed' }), answer('b'), answer('c')])).toEqual(['b'])
  })

  it('waits for no other request and for no other kind of entry, and nothing else waits for it', () => {
    expect(due([answer('a'), answer('b'), answer('c', { itemKey: 'acme:app:r-2' })])).toEqual(['a', 'c'])
    expect(due([answer('a'), answer('b', { kind: 'priority' })])).toEqual(['a', 'b'])
    expect(due([answer('a', { kind: 'priority' }), answer('b')])).toEqual(['a', 'b'])
  })

  it('sets no timer while it is held, so that a time that has come does not wake the page again and again', () => {
    const held = answer('b', { phase: 'retrying', nextAt: '2026-11-27T00:00:00Z' })
    expect(nextDueAt([answer('a', { phase: 'retrying', nextAt: '2026-11-27T01:00:05Z' }), held])).toBe(NOW + 5_000)
    expect(nextDueAt([answer('a'), held])).toBeUndefined()
    expect(nextDueAt([held])).toBe(NOW - 3_600_000)
  })
})

/** The outbox alone, over a node whose answers to the posts are given by hand. */
function overANodeAnsweringByHand() {
  const node = createMockNode()
  const current: { outbox: Outbox | undefined } = { outbox: undefined }
  const posts: { id: string; take: (status?: number) => void }[] = []
  const client = createApiClient(async (request) => {
    if (request.method !== 'POST') return node.handle(request)
    const sent = (await request.json()) as { envelope: { body: { id: string } } }
    return new Promise<Response>((resolve) => posts.push({ id: sent.envelope.body.id, take: (status = 200) => resolve(new Response('{"error":"no"}', { status, headers: { 'content-type': 'application/json' } })) }))
  })
  function Probe() {
    current.outbox = useOutbox()
    return null
  }
  const queryClient = createQueryClient([])
  render(
    <QueryClientProvider client={queryClient}>
      <ApiProvider client={client}>
        <OutboxProvider>
          <Probe />
        </OutboxProvider>
      </ApiProvider>
    </QueryClientProvider>,
  )
  const signInAs = (account: string): void => {
    queryClient.setQueryData(meQuery(client).queryKey, (me) => (me === undefined ? me : { ...me, account: { ...me.account, id: account } }))
  }
  return { outbox: (): Outbox => current.outbox as Outbox, posts, signInAs }
}

describe('the outbox', () => {
  beforeEach(() => window.localStorage.clear())
  afterEach(() => window.localStorage.clear())

  it('shows, sends and discards only the current account’s answers', async () => {
    const foreign = answer('other-account', { itemKey: 'acme:app:r-2' })
    const other = { ...foreign, envelope: { ...foreign.envelope, body: { ...foreign.envelope.body, account: 'another-account' } } }
    const stopped = { ...other, id: 'other-stopped', phase: 'failed' as const, envelope: { ...other.envelope, body: { ...other.envelope.body, id: 'other-stopped' } } }
    saveOutbox([other, stopped])
    const { outbox, posts } = overANodeAnsweringByHand()
    act(() => outbox().enqueue(answer('mine')))
    await waitFor(() => expect(posts.map((post) => post.id)).toContain('mine'))
    expect(posts.map((post) => post.id)).toEqual(['mine'])
    expect(outbox().entries.map((entry) => entry.id)).toEqual(['mine'])
    act(() => outbox().discard(stopped.id))
    expect(loadOutbox().slice(0, 2)).toEqual([other, stopped])
  })

  it('leaves an answer that waits for its next try while another account is on the page, also when it is sent again by hand', async () => {
    const { outbox, posts, signInAs } = overANodeAnsweringByHand()
    act(() => outbox().enqueue(answer('mine')))
    await waitFor(() => expect(posts).toHaveLength(1))
    act(() => posts[0]?.take(503))
    await waitFor(() => expect(outbox().entries[0]?.phase).toBe('retrying'))
    const ofAlice = outbox()
    act(() => signInAs('bob'))
    await waitFor(() => expect(outbox().entries).toEqual([]))
    act(() => ofAlice.sendAgain('mine'))
    act(() => outbox().sendAgain('mine'))
    expect(loadOutbox().map(({ id, phase }) => [id, phase])).toEqual([['mine', 'retrying']])
    expect(posts).toHaveLength(1)
    act(() => signInAs('alice'))
    await waitFor(() => expect(posts.map((post) => post.id)).toEqual(['mine', 'mine']))
  })

  it('keeps an answer another tab wrote before its storage event arrived', async () => {
    const { outbox } = overANodeAnsweringByHand()
    const otherTab = answer('other-tab', { phase: 'failed' })
    saveOutbox([otherTab])
    act(() => outbox().enqueue(answer('this-tab')))
    expect(loadOutbox().map((entry) => entry.id)).toEqual(['other-tab', 'this-tab'])
  })

  it('posts the next answer to a request once the node has taken the one before it', async () => {
    const { outbox, posts } = overANodeAnsweringByHand()
    act(() => outbox().enqueue(answer('comment')))
    act(() => outbox().enqueue(answer('decision')))
    act(() => outbox().enqueue(answer('other', { itemKey: 'acme:app:r-2' })))
    await waitFor(() => expect(posts.map((post) => post.id)).toEqual(['comment', 'other']))
    act(() => posts[0]?.take())
    await waitFor(() => expect(posts.map((post) => post.id)).toEqual(['comment', 'other', 'decision']))
  })

  it('gives up only an entry that stopped: one under way still holds the next', async () => {
    const { outbox, posts } = overANodeAnsweringByHand()
    act(() => outbox().enqueue(answer('comment')))
    act(() => outbox().enqueue(answer('decision')))
    await waitFor(() => expect(posts).toHaveLength(1))
    act(() => outbox().discard('comment'))
    expect(outbox().entries.map((entry) => entry.id)).toEqual(['comment', 'decision'])
    act(() => posts[0]?.take(409))
    await waitFor(() => expect(posts.map((post) => post.id)).toEqual(['comment', 'decision']))
    act(() => outbox().discard('comment'))
    expect(outbox().entries.map((entry) => entry.id)).toEqual(['decision'])
  })

  it('does not let a stale retry restart an answer after its refusal released the next one', async () => {
    const { outbox, posts } = overANodeAnsweringByHand()
    act(() => outbox().enqueue(answer('comment')))
    act(() => outbox().enqueue(answer('decision')))
    await waitFor(() => expect(posts.map((post) => post.id)).toEqual(['comment']))
    act(() => posts[0]?.take(503))
    await waitFor(() => expect(outbox().entries[0]?.phase).toBe('retrying'))
    const retry = outbox().sendAgain
    act(() => retry('comment'))
    await waitFor(() => expect(posts.map((post) => post.id)).toEqual(['comment', 'comment']))
    act(() => posts[1]?.take(409))
    await waitFor(() => expect(posts.map((post) => post.id)).toEqual(['comment', 'comment', 'decision']))
    act(() => retry('comment'))
    expect(outbox().entries[0]?.phase).toBe('failed')
    expect(posts.map((post) => post.id)).toEqual(['comment', 'comment', 'decision'])
  })
})
