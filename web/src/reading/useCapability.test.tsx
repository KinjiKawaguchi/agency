import { QueryClient, QueryClientProvider } from '@tanstack/react-query'
import { renderHook, waitFor } from '@testing-library/react'
import type { ReactNode } from 'react'
import { createApiClient } from '../api/client'
import { ApiProvider } from '../api/context'
import { useCapability } from './useCapability'

const about = (capabilities: string[]) => Response.json({ name: 'agency', version: '1', capabilities })
const wrapperOf = (answer: () => Promise<Response>) => {
  const client = createApiClient(async () => answer())
  const queries = new QueryClient({ defaultOptions: { queries: { retry: false } } })
  return function Wrapper({ children }: { children: ReactNode }) {
    return <ApiProvider client={client}><QueryClientProvider client={queries}>{children}</QueryClientProvider></ApiProvider>
  }
}

describe('useCapability', () => {
  it('is loading until the node has answered, not "no"', () => {
    const { result } = renderHook(() => useCapability('prioritize'), { wrapper: wrapperOf(() => new Promise(() => undefined)) })
    expect(result.current).toStrictEqual({ status: 'loading' })
  })

  it('is complete and true for a capability the node lists, and complete and false for one it does not', async () => {
    const wrapper = wrapperOf(() => Promise.resolve(about(['prioritize'])))
    const listed = renderHook(() => useCapability('prioritize'), { wrapper })
    const absent = renderHook(() => useCapability('createTicket'), { wrapper })
    await waitFor(() => expect(listed.result.current).toStrictEqual({ status: 'complete', value: true }))
    await waitFor(() => expect(absent.result.current).toStrictEqual({ status: 'complete', value: false }))
  })

  it('is unreadable when the node cannot say what it lists', async () => {
    const { result } = renderHook(() => useCapability('prioritize'), { wrapper: wrapperOf(() => Promise.resolve(Response.json({ error: 'The node is down.' }, { status: 503 }))) })
    await waitFor(() => expect(result.current.status).toBe('unreadable'))
  })

  it('asks nothing, and is loading, while it is not enabled', async () => {
    let asked = 0
    const wrapper = wrapperOf(() => { asked += 1; return Promise.resolve(about(['prioritize'])) })
    const { result } = renderHook(() => useCapability('prioritize', { enabled: false }), { wrapper })
    await new Promise((resolve) => setTimeout(resolve, 100))
    expect(result.current).toStrictEqual({ status: 'loading' })
    expect(asked).toBe(0)
  })
})
