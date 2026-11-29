import { QueryClientProvider } from '@tanstack/react-query'
import { renderHook, waitFor } from '@testing-library/react'
import type { ReactNode } from 'react'
import { createApiClient } from '../api/client'
import { ApiProvider } from '../api/context'
import { createQueryClient } from '../app/queryClient'
import { createMockNode } from '../mock/node'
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
  return renderHook(() => useTicketsAccess(), { wrapper })
}

const asked = (requests: Request[]) => requests.filter((request) => new URL(request.url).pathname.endsWith('/tickets'))

describe('whether the owner has the screen of all the work', () => {
  it('is there for the owner of a node that lists the capability and answers', async () => {
    const { result } = accessOn(createMockNode({ tickets: true, moreOrgs: false }))
    await waitFor(() => expect(result.current).toEqual({ status: 'available', orgs: ['acme'] }))
  })

  it('is not there, and the node is not asked, when it does not list the capability', async () => {
    const node = createMockNode({ moreOrgs: false })
    const requests: Request[] = []
    const { result } = accessOn(node, (request) => {
      requests.push(request)
      return node.handle(request)
    })
    await waitFor(() => expect(result.current).toEqual({ status: 'none' }))
    expect(asked(requests)).toEqual([])
  })

  it('is not there for a member the node hosts, who is never the owner, and nothing is asked for them', async () => {
    const node = createMockNode({ tickets: true, moreOrgs: false, guest: { member: 'carol', label: 'Carol' } })
    const requests: Request[] = []
    const { result } = accessOn(node, (request) => {
      requests.push(request)
      return node.handle(request)
    })
    await waitFor(() => expect(result.current).toEqual({ status: 'none' }))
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
