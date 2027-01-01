import { QueryClient, QueryClientProvider } from '@tanstack/react-query'
import { renderHook } from '@testing-library/react'
import type { PropsWithChildren } from 'react'
import { createApiClient, type ApiClient } from '@/api/client'
import type { Me } from '@/api/clientApi'
import { ApiProvider } from '@/api/context'
import { holdKey, type Move } from '@/api/moves'
import { meQuery, TEAM_KEY } from '@/api/queries'
import { sampleTeamView } from '@/api/teamview'
import { requestKey } from '@/api/teams'
import { openItems } from '@/entities/request'
import * as outbox from '@/entities/outbox'
import { createTestNode } from '@/test/testDevice'
import { teamOf } from '@/test/views'
import { useCheckAnswer } from './useCheckAnswer'

async function answerCheck(read: ApiClient['teamSnapshot']) {
  const node = createTestNode()
  const api = createApiClient(node.handle)
  const me = await api.me()
  const client = new QueryClient()
  client.setQueryData(meQuery(api).queryKey, me)
  vi.spyOn(api, 'teamSnapshot').mockImplementation(read)
  const wrapper = ({ children }: PropsWithChildren) => (
    <QueryClientProvider client={client}><ApiProvider client={api}>{children}</ApiProvider></QueryClientProvider>
  )
  const [item] = openItems([teamOf(sampleTeamView)])
  if (item === undefined) throw new Error('No request in the sample team')
  const { result } = renderHook(() => useCheckAnswer()(item, me.account.id), { wrapper })
  return () => result.current.read()
}

it('lets the shown answer proceed when the node cannot be read', async () => {
  const read = vi.fn().mockRejectedValue(new TypeError('The connection is out'))
  const check = await answerCheck(read)
  await expect(check()).resolves.toBeUndefined()
  expect(read).toHaveBeenCalledOnce()
})

it('lets the shown answer proceed after three seconds without a reply', async () => {
  const read = vi.fn<ApiClient['teamSnapshot']>(() => new Promise(() => {}))
  const check = await answerCheck(read)
  vi.useFakeTimers()
  try {
    const proceed = vi.fn()
    void check().then(proceed)
    await vi.advanceTimersByTimeAsync(2_999)
    expect(proceed).not.toHaveBeenCalled()
    await vi.advanceTimersByTimeAsync(1)
    expect(proceed).toHaveBeenCalledOnce()
    expect(read.mock.calls[0]?.[3]?.aborted).toBe(true)
  } finally {
    vi.useRealTimers()
  }
})

describe('whom an answer is signed for', () => {
  const [item] = openItems([teamOf(sampleTeamView)])
  function accountFor(account: string | undefined, viewer: Me | undefined) {
    const api = createApiClient(createTestNode().handle)
    const client = new QueryClient()
    client.setQueryData(meQuery(api).queryKey, viewer)
    const wrapper = ({ children }: PropsWithChildren) => (
      <QueryClientProvider client={client}><ApiProvider client={api}>{children}</ApiProvider></QueryClientProvider>
    )
    return renderHook(() => useCheckAnswer()(item!, account), { wrapper }).result.current.account
  }

  it('is the account that gave it while the page has that one', async () => {
    const me = await createApiClient(createTestNode().handle).me()
    expect(accountFor('alice', me)()).toBe('alice')
    expect(accountFor('bob', me)).toThrow('otherAccount')
  })

  it('is nobody where either is not known', async () => {
    const me = await createApiClient(createTestNode().handle).me()
    expect(accountFor('alice', undefined)).toThrow('otherAccount')
    expect(accountFor(undefined, me)).toThrow('otherAccount')
    expect(accountFor(undefined, undefined)).toThrow('otherAccount')
  })
})

describe('a request that the viewer has just moved', () => {
  afterEach(() => vi.restoreAllMocks())
  const [, request] = sampleTeamView.requests
  if (request === undefined) throw new Error('The sample team has a second request.')
  const [item] = openItems([teamOf({ ...sampleTeamView, requests: [request] })])
  if (item === undefined) throw new Error('The second request waits for the viewer.')

  /** Checks an answer on a node that lists the request as put off, with what the viewer has done laid over it. */
  async function checkOver(moves: readonly Move[]) {
    const node = createTestNode({ requestHolds: true, held: { [request!.id]: { at: '2026-11-24T12:00:00Z' } } })
    const api = createApiClient(node.handle)
    const me = await api.me()
    const client = new QueryClient()
    client.setQueryData(meQuery(api).queryKey, me)
    client.setQueryData([...TEAM_KEY, 'acme', 'app'], { status: 'ready', team: { ...teamOf(sampleTeamView), hasGroups: true }, began: 0 })
    const empty = renderHook(() => outbox.useOutbox()).result.current
    vi.spyOn(outbox, 'useOutbox').mockReturnValue({ ...empty, moves })
    const wrapper = ({ children }: PropsWithChildren) => (
      <QueryClientProvider client={client}><ApiProvider client={api}>{children}</ApiProvider></QueryClientProvider>
    )
    const { result } = renderHook(() => useCheckAnswer()(item!, me.account.id, ({ held }) => held === undefined), { wrapper })
    return result.current.read()
  }

  it('is checked where the viewer sees it: one that is being taken back can be answered', async () => {
    await expect(checkOver([{ key: holdKey(requestKey(sampleTeamView, request)), into: {} }])).resolves.toBeUndefined()
  })

  it('is checked as the node says where nothing is on its way', async () => {
    await expect(checkOver([])).rejects.toThrow('gone')
  })
})
