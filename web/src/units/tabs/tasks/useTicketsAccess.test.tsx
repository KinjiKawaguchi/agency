import { QueryClientProvider } from '@tanstack/react-query'
import { act, renderHook, waitFor } from '@testing-library/react'
import type { ReactNode } from 'react'
import { createApiClient } from '../../../api/client'
import { ApiProvider } from '../../../api/context'
import { createQueryClient } from '../../../api/queryClient'
import { createMockNode } from '../../../mock/node'
import { useTicketsAccess } from './useTicketsAccess'

type Node = ReturnType<typeof createMockNode>

function accessOn(node: Node, handle: (request: Request) => Promise<Response> = (request) => node.handle(request)) {
  const client = createApiClient(handle)
  const queryClient = createQueryClient([0, 0])
  const wrapper = ({ children }: { children: ReactNode }) => (
    <QueryClientProvider client={queryClient}>
      <ApiProvider client={client}>{children}</ApiProvider>
    </QueryClientProvider>
  )
  return { ...renderHook(() => useTicketsAccess(), { wrapper }), queryClient }
}

const asked = (requests: Request[]) => requests.filter((request) => new URL(request.url).pathname.endsWith('/tickets'))

describe('whether the owner has the screen of all the work', () => {
  it('is there for the owner of a node that lists the capability and answers', async () => {
    const { result } = accessOn(createMockNode({ tickets: true, moreOrgs: false }))
    await waitFor(() => expect(result.current).toMatchObject({ status: 'available', orgs: ['acme'] }))
  })

  it('is not there, and the node is not asked, when it does not list the capability', async () => {
    const node = createMockNode({ moreOrgs: false })
    const requests: Request[] = []
    const { result } = accessOn(node, (request) => {
      requests.push(request)
      return node.handle(request)
    })
    await waitFor(() => expect(result.current).toMatchObject({ status: 'none' }))
    expect(asked(requests)).toEqual([])
  })

  it('is not there for a member the node hosts, who is never the owner, and nothing is asked for them', async () => {
    const node = createMockNode({ tickets: true, moreOrgs: false, guest: { member: 'carol', label: 'Carol' } })
    const requests: Request[] = []
    const { result } = accessOn(node, (request) => {
      requests.push(request)
      return node.handle(request)
    })
    await waitFor(() => expect(result.current).toMatchObject({ status: 'none' }))
    expect(asked(requests)).toEqual([])
  })

  it('is not known, rather than gone, when the read fails', async () => {
    const node = createMockNode({ tickets: true, moreOrgs: false })
    const { result } = accessOn(node, (request) =>
      new URL(request.url).pathname.endsWith('/tickets') ? Promise.resolve(new Response('{"error":"down"}', { status: 503 })) : node.handle(request),
    )
    await waitFor(() => expect(result.current.status).toBe('unknown'))
  })
})

const failure = (status: number) => new Response(JSON.stringify({ error: `failure ${status}` }), { status })

describe('tickets access for each org', () => {
  it.each([403, 404])('keeps a %s refusal separate from another org’s failed read', async (status) => {
    const node = createMockNode({ tickets: true, moreOrgs: true })
    const { result } = accessOn(node, async (request) => {
      const path = new URL(request.url).pathname
      return path.endsWith('/tickets') ? failure(path.includes('/acme/') ? status : 503) : node.handle(request)
    })
    await waitFor(() => expect(result.current.byOrg.get('lab')?.status).toBe('unknown'))
    expect(result.current.byOrg.get('acme')).toEqual({ status: 'none' })
    expect(result.current.byOrg.get('lab')).toMatchObject({ status: 'unknown', error: { status: 503 } })
    expect(result.current.status).toBe('unknown')
  })

  it('keeps a failed org selectable alongside an org whose read answered', async () => {
    const node = createMockNode({ tickets: true, moreOrgs: true })
    const { result } = accessOn(node, async (request) => {
      const path = new URL(request.url).pathname
      return path.endsWith('/tickets') && !path.includes('/acme/') ? failure(503) : node.handle(request)
    })
    await waitFor(() => expect(result.current.byOrg.get('lab')?.status).toBe('unknown'))
    // Each org is read apart, so the failure of one says nothing of whether the other has answered.
    await waitFor(() => expect(result.current.byOrg.get('acme')).toEqual({ status: 'available' }))
    expect(result.current).toMatchObject({ status: 'available', orgs: ['acme'] })
  })

  it('does not turn another org’s pending read into a refusal', async () => {
    const node = createMockNode({ tickets: true, moreOrgs: true })
    const { result } = accessOn(node, async (request) => {
      const path = new URL(request.url).pathname
      if (path === '/api/orgs/lab/tickets') return new Promise<Response>(() => {})
      return path.endsWith('/tickets') ? failure(403) : node.handle(request)
    })
    await waitFor(() => expect(result.current.byOrg.get('acme')?.status).toBe('none'))
    expect(result.current.byOrg.get('lab')).toEqual({ status: 'loading' })
    expect(result.current.status).toBe('loading')
  })

  it.each([403, 404])('removes stale readable data when an org later answers %s', async (status) => {
    const node = createMockNode({ tickets: true, moreOrgs: false })
    let denied = false
    const { result, queryClient } = accessOn(node, async (request) =>
      denied && new URL(request.url).pathname.endsWith('/tickets') ? failure(status) : node.handle(request))
    await waitFor(() => expect(result.current.byOrg.get('acme')?.status).toBe('available'))
    denied = true
    await act(async () => { await queryClient.refetchQueries({ queryKey: ['tickets'] }) })
    await waitFor(() => expect(result.current.byOrg.get('acme')).toEqual({ status: 'none' }))
    expect(result.current.status).toBe('none')
  })
})
