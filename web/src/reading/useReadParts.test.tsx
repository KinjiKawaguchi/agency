import { QueryClient, QueryClientProvider } from '@tanstack/react-query'
import { renderHook, waitFor } from '@testing-library/react'
import type { ReactNode } from 'react'
import { useReadParts } from './useReadParts'

const wrapper = (client: QueryClient) =>
  function Wrapper({ children }: { children: ReactNode }) {
    return <QueryClientProvider client={client}>{children}</QueryClientProvider>
  }
const quiet = () => new QueryClient({ defaultOptions: { queries: { retry: false } } })
const part = (name: string, queryFn: () => Promise<string>) => ({ queryKey: ['part', name], queryFn })

describe('the reading of each part of a read', () => {
  it('is nothing for no part, and a reading of each part in the order of the queries', async () => {
    const none = renderHook(() => useReadParts([]), { wrapper: wrapper(quiet()) })
    expect(none.result.current).toEqual([])
    const { result } = renderHook(() => useReadParts([part('a', () => Promise.resolve('A')), part('b', () => new Promise(() => undefined)), part('c', () => Promise.reject(new Error('down')))]), { wrapper: wrapper(quiet()) })
    await waitFor(() => expect(result.current[2]?.reading.status).toBe('unreadable'))
    expect(result.current.map((one) => one.reading.status)).toEqual(['complete', 'loading', 'unreadable'])
    expect(result.current[0]?.reading).toEqual({ status: 'complete', value: 'A' })
    expect(result.current[2]?.reading).toMatchObject({ status: 'unreadable', failures: [{ why: 'down' }] })
  })

  it('says when each part last answered, an answer or a failure, and 0 before either', async () => {
    const { result } = renderHook(() => useReadParts([part('a', () => Promise.resolve('A')), part('b', () => new Promise(() => undefined)), part('c', () => Promise.reject(new Error('down')))]), { wrapper: wrapper(quiet()) })
    expect(result.current[1]?.answeredAt).toBe(0)
    await waitFor(() => expect(result.current[2]?.answeredAt).toBeGreaterThan(0))
    expect(result.current[0]?.answeredAt).toBeGreaterThan(0)
    expect(result.current[1]?.answeredAt).toBe(0)
  })

  it('follows a list that changes in number', async () => {
    const queries = { current: [part('a', () => Promise.resolve('A'))] }
    const { result, rerender } = renderHook(() => useReadParts(queries.current), { wrapper: wrapper(quiet()) })
    await waitFor(() => expect(result.current).toHaveLength(1))
    queries.current = [part('a', () => Promise.resolve('A')), part('d', () => Promise.resolve('D'))]
    rerender()
    await waitFor(() => expect(result.current.map((one) => one.reading.status)).toEqual(['complete', 'complete']))
  })
})
