import { QueryClient, QueryClientProvider } from '@tanstack/react-query'
import { renderHook, waitFor } from '@testing-library/react'
import type { ReactNode } from 'react'
import { useReadDetail } from './useReadDetail'

const wrapper = (client: QueryClient) =>
  function Wrapper({ children }: { children: ReactNode }) {
    return <QueryClientProvider client={client}>{children}</QueryClientProvider>
  }
const quiet = () => new QueryClient({ defaultOptions: { queries: { retry: false } } })

describe('a read with its failure and its times', () => {
  it('has no failure and no time before the node has answered', () => {
    const { result } = renderHook(() => useReadDetail({ queryKey: ['pending'], queryFn: () => new Promise<string>(() => undefined) }), { wrapper: wrapper(quiet()) })
    expect(result.current).toEqual({ reading: { status: 'loading' }, failure: undefined, readAt: 0, failedAt: 0 })
  })

  it('has the answer and when it was read, and no failure', async () => {
    const { result } = renderHook(() => useReadDetail({ queryKey: ['answered'], queryFn: () => Promise.resolve('A') }), { wrapper: wrapper(quiet()) })
    await waitFor(() => expect(result.current.reading.status).toBe('complete'))
    expect(result.current.failure).toBeUndefined()
    expect(result.current.readAt).toBeGreaterThan(0)
    expect(result.current.failedAt).toBe(0)
  })

  it('has the failure itself, and when it came, when nothing was read', async () => {
    const down = new Error('down')
    const { result } = renderHook(() => useReadDetail({ queryKey: ['failed'], queryFn: () => Promise.reject(down) }), { wrapper: wrapper(quiet()) })
    await waitFor(() => expect(result.current.reading.status).toBe('unreadable'))
    expect(result.current.failure).toBe(down)
    expect(result.current.failedAt).toBeGreaterThan(0)
    expect(result.current.readAt).toBe(0)
  })

  it('keeps the failure of a later read beside the answer it holds, and both times', async () => {
    const client = quiet()
    let isDown = false
    const down = new Error('later')
    const options = { queryKey: ['refreshed'], queryFn: () => (isDown ? Promise.reject(down) : Promise.resolve('A')) }
    const { result } = renderHook(() => useReadDetail(options), { wrapper: wrapper(client) })
    await waitFor(() => expect(result.current.reading.status).toBe('complete'))
    isDown = true
    await client.refetchQueries({ queryKey: ['refreshed'] })
    await waitFor(() => expect(result.current.failure).toBe(down))
    expect(result.current.reading).toMatchObject({ status: 'complete', value: 'A', refreshFailed: 'later' })
    expect(result.current.readAt).toBeGreaterThan(0)
    expect(result.current.failedAt).toBeGreaterThan(0)
  })
})
