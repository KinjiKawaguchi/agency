import { QueryClientProvider } from '@tanstack/react-query'
import { act, renderHook, waitFor } from '@testing-library/react'
import type { ReactNode } from 'react'
import { ApiError, createApiClient } from '../api/client'
import { ApiProvider } from '../api/context'
import { ticketsQuery } from '../api/lazyQueries/tickets'
import { createQueryClient } from '../app/queryClient'
import { createMockNode } from '../mock/node'
import { isNotTheOwner, useOwnerAccess } from './useOwnerAccess'

type Node = ReturnType<typeof createMockNode>
type Handle = (request: Request) => Promise<Response>

const failure = (status: number) => new Response(JSON.stringify({ error: `failure ${status}` }), { status })
const never = () => new Promise<Response>(() => {})
const pathOf = (request: Request) => new URL(request.url).pathname

function accessOn(node: Node, capability: string | undefined, handle: Handle = (request) => node.handle(request)) {
  const queryClient = createQueryClient([0, 0])
  const wrapper = ({ children }: { children: ReactNode }) => (
    <QueryClientProvider client={queryClient}>
      <ApiProvider client={createApiClient(handle)}>{children}</ApiProvider>
    </QueryClientProvider>
  )
  return { ...renderHook(() => useOwnerAccess(capability, ticketsQuery), { wrapper }), queryClient }
}

/** The paths asked, and a node that answers all of them except those `isHeld` names, which it never answers. */
const recording = (node: Node, isHeld: (request: Request) => boolean = () => false) => {
  const requests: string[] = []
  const handle: Handle = (request) => {
    requests.push(pathOf(request))
    return isHeld(request) ? never() : node.handle(request)
  }
  return { requests, handle }
}

describe('who is the owner of what a page shows', () => {
  it.each(['tickets', undefined])('is not known while the viewer is being read, which is not "none", and no org is asked (capability %s)', async (capability) => {
    const node = createMockNode({ tickets: true })
    const { requests, handle } = recording(node, (request) => pathOf(request) === '/api/me')
    const { result } = accessOn(node, capability, handle)
    await waitFor(() => expect(requests).toContain('/api/me'))
    await new Promise((resolve) => setTimeout(resolve, 30))
    expect(result.current.status).toBe('loading')
    expect(requests).toEqual(['/api/me'])
  })

  it('is not known while what the node says of itself is being read, and no org is asked', async () => {
    const node = createMockNode({ tickets: true })
    const { requests, handle } = recording(node, (request) => pathOf(request) === '/api/about')
    const { result } = accessOn(node, 'tickets', handle)
    await waitFor(() => expect(requests).toContain('/api/about'))
    await new Promise((resolve) => setTimeout(resolve, 30))
    expect(result.current.status).toBe('loading')
    expect(requests.some((path) => path.endsWith('/tickets'))).toBe(false)
  })

  it('is unknown, not none, when the viewer cannot be read', async () => {
    const node = createMockNode({ tickets: true })
    const { result } = accessOn(node, 'tickets', (request) => (pathOf(request) === '/api/me' ? Promise.resolve(failure(503)) : node.handle(request)))
    await waitFor(() => expect(result.current).toMatchObject({ status: 'unknown', error: { status: 503 } }))
  })

  it('is none for a member the node hosts, and nothing is asked of the node for them, what it says of itself included', async () => {
    const node = createMockNode({ tickets: true, moreOrgs: false, guest: { member: 'carol', label: 'Carol' } })
    const { requests, handle } = recording(node)
    const { result } = accessOn(node, 'tickets', handle)
    await waitFor(() => expect(result.current.status).toBe('none'))
    expect(requests.filter((path) => path !== '/api/me')).toEqual([])
  })

  it('is none, and no org is asked, when the node does not list the capability', async () => {
    const node = createMockNode({ moreOrgs: false })
    const { requests, handle } = recording(node)
    const { result } = accessOn(node, 'tickets', handle)
    await waitFor(() => expect(result.current.status).toBe('none'))
    expect(requests.some((path) => path.endsWith('/tickets'))).toBe(false)
  })

  it('is unknown, not none, when what the node says of itself cannot be read', async () => {
    const node = createMockNode({ tickets: true })
    const { result } = accessOn(node, 'tickets', (request) => (pathOf(request) === '/api/about' ? Promise.resolve(failure(503)) : node.handle(request)))
    await waitFor(() => expect(result.current).toMatchObject({ status: 'unknown', error: { status: 503 } }))
  })

  it('does not ask what the node says of itself when the page needs no capability', async () => {
    const node = createMockNode({ tickets: true, moreOrgs: false })
    const { requests, handle } = recording(node)
    const { result } = accessOn(node, undefined, handle)
    await waitFor(() => expect(result.current).toMatchObject({ status: 'available', orgs: ['acme'] }))
    expect(requests).not.toContain('/api/about')
  })

  it.each([403, 404])('is none when the node answers %s to the owner’s read, which is the test', async (status) => {
    const node = createMockNode({ tickets: true, moreOrgs: false })
    const { result } = accessOn(node, 'tickets', (request) => (pathOf(request).endsWith('/tickets') ? Promise.resolve(failure(status)) : node.handle(request)))
    await waitFor(() => expect(result.current.status).toBe('none'))
    expect(result.current.byOrg.get('acme')).toEqual({ status: 'none' })
  })

  it('is unknown, not none, when the read fails for another reason: an outage does not take the page away', async () => {
    const node = createMockNode({ tickets: true, moreOrgs: false })
    const { result } = accessOn(node, 'tickets', (request) => (pathOf(request).endsWith('/tickets') ? Promise.resolve(failure(503)) : node.handle(request)))
    await waitFor(() => expect(result.current).toMatchObject({ status: 'unknown', error: { status: 503 } }))
  })

  it('is not known while an org is being read, and is available as soon as one org answers', async () => {
    const node = createMockNode({ tickets: true, moreOrgs: true })
    const { result } = accessOn(node, 'tickets', (request) => (pathOf(request) === '/api/orgs/lab/tickets' ? never() : node.handle(request)))
    await waitFor(() => expect(result.current).toMatchObject({ status: 'available', orgs: ['acme'] }))
    expect(result.current.byOrg.get('lab')).toEqual({ status: 'loading' })
  })

  it('is loading, not none, when the only org that has not answered is the one that could say yes', async () => {
    const node = createMockNode({ tickets: true, moreOrgs: true })
    const { result } = accessOn(node, 'tickets', (request) => {
      if (pathOf(request) === '/api/orgs/lab/tickets') return never()
      return pathOf(request).endsWith('/tickets') ? Promise.resolve(failure(403)) : node.handle(request)
    })
    await waitFor(() => expect(result.current.byOrg.get('acme')).toEqual({ status: 'none' }))
    expect(result.current.status).toBe('loading')
  })

  it('takes an org away when it refuses after it answered, and keeps it when a later read fails for another reason', async () => {
    const node = createMockNode({ tickets: true, moreOrgs: false })
    let status = 0
    const { result, queryClient } = accessOn(node, 'tickets', (request) => (status !== 0 && pathOf(request).endsWith('/tickets') ? Promise.resolve(failure(status)) : node.handle(request)))
    await waitFor(() => expect(result.current.status).toBe('available'))
    status = 503
    await act(async () => { await queryClient.refetchQueries({ queryKey: ['tickets'] }) })
    expect(result.current).toMatchObject({ status: 'available', orgs: ['acme'] })
    status = 403
    await act(async () => { await queryClient.refetchQueries({ queryKey: ['tickets'] }) })
    await waitFor(() => expect(result.current.status).toBe('none'))
  })
})

describe('the node’s refusal to anyone who is not the owner', () => {
  it.each([[403, true], [404, true], [401, false], [500, false], [503, false]])('%s is a refusal: %s', (status, expected) => {
    expect(isNotTheOwner(new ApiError('x', status))).toBe(expected)
  })

  it('is no refusal for what is not an answer of the node', () => {
    expect(isNotTheOwner(new Error('down'))).toBe(false)
    expect(isNotTheOwner(undefined)).toBe(false)
  })
})
