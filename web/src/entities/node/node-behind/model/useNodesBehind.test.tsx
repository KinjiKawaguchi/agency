import { QueryClientProvider } from '@tanstack/react-query'
import { act, renderHook, waitFor } from '@testing-library/react'
import type { ReactNode } from 'react'
import type { NodeConvergenceEntry } from '@/api/clientApi'
import { createApiClient } from '@/api/client'
import { ApiProvider } from '@/api/context'
import { createQueryClient } from '@/api/queryClient'
import { createMockNode } from '@/mock/node'
import { BEHIND_SINCE, convergenceWith, justBehind, late, lateNoTime, notOffered, unreadable } from '@/test/nodesBehind'
import { useNodesBehind } from './useNodesBehind'

const AGAIN_MS = 5 * 60_000
const ROUTE = /^\/api\/orgs\/([^/]+)\/convergence$/

type Options = NonNullable<Parameters<typeof createMockNode>[0]>

/** The late nodes as a page reads them, from a home node that answers `nodes`, or with `status`. */
function read(nodes: readonly NodeConvergenceEntry[], { only, status, ...options }: { only?: string; status?: number } & Options = {}) {
  const node = createMockNode({ convergence: true, ...options })
  const now = { nodes, status }
  const asked: string[] = []
  const handle = async (request: Request) => {
    const org = ROUTE.exec(new URL(request.url).pathname)?.[1]
    if (org === undefined) return node.handle(request)
    asked.push(org)
    return now.status === undefined ? Response.json(convergenceWith(now.nodes, org)) : Response.json({ error: 'no' }, { status: now.status })
  }
  const queryClient = createQueryClient([0, 0])
  const wrapper = ({ children }: { children: ReactNode }) => (
    <QueryClientProvider client={queryClient}>
      <ApiProvider client={createApiClient(handle)}>{children}</ApiProvider>
    </QueryClientProvider>
  )
  return { ...renderHook(() => useNodesBehind(only), { wrapper }), asked, now }
}

const pass = (ms: number) => act(() => vi.advanceTimersByTimeAsync(ms))
const namesOf = (nodes: readonly { name: string }[]) => nodes.map(({ name }) => name)

beforeEach(() => void vi.useFakeTimers({ shouldAdvanceTime: true }))
afterEach(() => void vi.useRealTimers())

describe('the nodes that are behind on the changes of an organization', () => {
  it('are those that the home node calls late, each with what it holds and since when', async () => {
    const { result } = read([late(1), lateNoTime(2)])
    await waitFor(() => expect(result.current).toHaveLength(2))
    expect(result.current).toEqual([
      { key: 'acme/https://n1.example', name: 'Node 1', since: BEHIND_SINCE, held: 4, newest: 5 },
      { key: 'acme/https://n2.example', name: 'Node 2', since: undefined, held: 4, newest: 5 },
    ])
  })

  it('are none while each node is up to date, only just behind, cannot be read or does not say', async () => {
    const { result, asked } = read([justBehind, unreadable, notOffered])
    await waitFor(() => expect(asked).toEqual(['acme']))
    await pass(100)
    expect(result.current).toEqual([])
  })

  it('are asked for again every five minutes, and are gone once they have caught up', async () => {
    const { result, asked, now } = read([late(1)])
    await waitFor(() => expect(result.current).toHaveLength(1))
    now.nodes = []
    await pass(AGAIN_MS - 10_000)
    expect(asked).toHaveLength(1)
    await pass(20_000)
    expect(asked).toHaveLength(2)
    await waitFor(() => expect(result.current).toEqual([]))
  })

  it('carry the name of their organization where the owner has several, and not where one alone is asked for', async () => {
    const all = read([late(1)], { chart: 'sample', moreOrgs: true })
    await waitFor(() => expect(all.result.current.length).toBeGreaterThan(1))
    expect(namesOf(all.result.current)[0]).toBe('Acme / Node 1')
    expect(new Set(all.result.current.map(({ key }) => key)).size).toBe(all.result.current.length)
    const one = read([late(1)], { chart: 'sample', moreOrgs: true, only: 'acme' })
    await waitFor(() => expect(namesOf(one.result.current)).toEqual(['Node 1']))
    expect(one.asked).toEqual(['acme'])
  })

  it('are not asked for by a member that the node hosts', async () => {
    const { result, asked } = read([late(1)], { guest: { member: 'dave', label: 'Dave' } })
    await pass(AGAIN_MS + 1000)
    expect(asked).toEqual([])
    expect(result.current).toEqual([])
  })

  it('are not asked for from a node that does not offer it', async () => {
    const { result, asked } = read([late(1)], { convergence: false })
    await pass(AGAIN_MS + 1000)
    expect(asked).toEqual([])
    expect(result.current).toEqual([])
  })

  it('are not asked for again once the node says that the viewer is not its owner', async () => {
    const { result, asked } = read([late(1)], { status: 403 })
    await waitFor(() => expect(asked.length).toBeGreaterThan(0))
    await pass(1000)
    const count = asked.length
    await pass(3 * AGAIN_MS)
    expect(asked).toHaveLength(count)
    expect(result.current).toEqual([])
  })

  it('are asked for again after an answer that failed', async () => {
    const { result, asked, now } = read([late(1)], { status: 503 })
    await waitFor(() => expect(asked.length).toBeGreaterThan(0))
    await pass(1000)
    expect(result.current).toEqual([])
    now.status = undefined
    await pass(AGAIN_MS)
    await waitFor(() => expect(namesOf(result.current)).toEqual(['Node 1']))
  })
})
