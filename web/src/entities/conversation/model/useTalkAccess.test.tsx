import { QueryClientProvider } from '@tanstack/react-query'
import { act, renderHook, waitFor } from '@testing-library/react'
import type { ReactNode } from 'react'
import { createApiClient } from '@/api/client'
import { ApiProvider } from '@/api/context'
import { createQueryClient } from '@/api/queryClient'
import { createMockNode } from '@/mock/node'
import { useTalkAccess } from './useTalkAccess'

type Node = ReturnType<typeof createMockNode>

const failure = (status: number) => new Response(JSON.stringify({ error: `failure ${status}` }), { status })
const hang = () => new Promise<Response>(() => {})

/** What the viewer's access to the talk screens is, when the node answers as `handle` does for each path. */
function accessOn(node: Node, handle: (request: Request, path: string) => Promise<Response> | undefined = () => undefined) {
  const paths: string[] = []
  const client = createApiClient((request) => {
    const path = new URL(request.url).pathname
    paths.push(path)
    return handle(request, path) ?? node.handle(request)
  })
  const queryClient = createQueryClient([0, 0])
  const wrapper = ({ children }: { children: ReactNode }) => (
    <QueryClientProvider client={queryClient}>
      <ApiProvider client={client}>{children}</ApiProvider>
    </QueryClientProvider>
  )
  return { ...renderHook(() => useTalkAccess(), { wrapper }), paths, queryClient }
}

const talkNode = () => createMockNode({ conversations: true, moreOrgs: false })

describe('whether the viewer has conversations with agents to show', () => {
  it('is not known while the viewer is being read, and is not "no"', () => {
    const { result } = accessOn(talkNode(), (_request, path) => (path === '/api/me' ? hang() : undefined))
    expect(result.current).toEqual({ status: 'loading' })
  })

  it('is not known, rather than gone, when the viewer cannot be read', async () => {
    const { result } = accessOn(talkNode(), (_request, path) => (path === '/api/me' ? Promise.resolve(failure(503)) : undefined))
    await waitFor(() => expect(result.current.status).toBe('unknown'))
    expect(result.current).toMatchObject({ error: { status: 503 } })
  })

  it('is not there for a member the node hosts, and nothing is asked of the node for them', async () => {
    const { result, paths } = accessOn(createMockNode({ conversations: true, moreOrgs: false, guest: { member: 'carol', label: 'Carol' } }))
    await waitFor(() => expect(result.current).toEqual({ status: 'none' }))
    expect(paths).not.toContain('/api/about')
    expect(paths).not.toContain('/api/conversations')
  })

  it('does not use another feature’s cached capabilities to ask for a hosted member’s conversations', async () => {
    const { result, paths, queryClient } = accessOn(createMockNode({ conversations: true, guest: { member: 'carol', label: 'Carol' } }))
    await waitFor(() => expect(result.current.status).toBe('none'))
    await act(async () => {
      queryClient.setQueryData(['about'], { capabilities: ['agentMessages'] })
      await new Promise((resolve) => setTimeout(resolve, 10))
    })
    expect(paths).not.toContain('/api/conversations')
  })

  it('is not known while the node has not said what it lists, and is not "no"', async () => {
    const { result, paths } = accessOn(talkNode(), (_request, path) => (path === '/api/about' ? hang() : undefined))
    await waitFor(() => expect(paths).toContain('/api/about'))
    expect(result.current).toEqual({ status: 'loading' })
  })

  it('is not known, rather than gone, when what the node lists cannot be read', async () => {
    const { result } = accessOn(talkNode(), (_request, path) => (path === '/api/about' ? Promise.resolve(failure(503)) : undefined))
    await waitFor(() => expect(result.current.status).toBe('unknown'))
    expect(result.current).toMatchObject({ error: { status: 503 } })
  })

  it('is not there, and the list is not asked, when the node does not list the capability', async () => {
    const { result, paths } = accessOn(createMockNode({ moreOrgs: false }))
    await waitFor(() => expect(result.current).toEqual({ status: 'none' }))
    expect(paths).not.toContain('/api/conversations')
  })

  it('is not known while the list has not answered, and is not "no"', async () => {
    const { result, paths } = accessOn(talkNode(), (_request, path) => (path === '/api/conversations' ? hang() : undefined))
    await waitFor(() => expect(paths).toContain('/api/conversations'))
    expect(result.current).toEqual({ status: 'loading' })
  })

  it('is there once the list answers, and holds the list that was read', async () => {
    const { result } = accessOn(talkNode())
    await waitFor(() => expect(result.current.status).toBe('available'))
    const access = result.current
    expect(access.status === 'available' && access.list.agents.map((agent) => agent.label)).toContain('SWE 1')
  })

  it.each([403, 404])('is not there for anyone the node answers %s, which says nothing of why', async (status) => {
    const { result } = accessOn(talkNode(), (_request, path) => (path === '/api/conversations' ? Promise.resolve(failure(status)) : undefined))
    await waitFor(() => expect(result.current).toEqual({ status: 'none' }))
  })

  it('stops showing the cached list when the node refuses the next read', async () => {
    let allowed = true
    const { result, queryClient } = accessOn(talkNode(), (_request, path) => path === '/api/conversations' && !allowed ? Promise.resolve(failure(403)) : undefined)
    await waitFor(() => expect(result.current.status).toBe('available'))
    allowed = false
    await act(async () => queryClient.refetchQueries({ queryKey: ['conversations'] }))
    await waitFor(() => expect(result.current.status).toBe('none'))
  })

  it.each([500, 502, 503])('is not known, rather than gone, when the list fails with %s', async (status) => {
    const { result } = accessOn(talkNode(), (_request, path) => (path === '/api/conversations' ? Promise.resolve(failure(status)) : undefined))
    await waitFor(() => expect(result.current.status).toBe('unknown'))
    expect(result.current).toMatchObject({ error: { status } })
  })
})
