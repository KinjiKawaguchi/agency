import { QueryClient, QueryClientProvider, useQueries, useQuery } from '@tanstack/react-query'
import { renderHook, waitFor } from '@testing-library/react'
import type { ReactNode } from 'react'
import { useReading, useReadings } from './useReading'

const wrapper = (client: QueryClient) =>
  function Wrapper({ children }: { children: ReactNode }) {
    return <QueryClientProvider client={client}>{children}</QueryClientProvider>
  }
const quiet = () => new QueryClient({ defaultOptions: { queries: { retry: false } } })

describe('useReading', () => {
  it('is loading until the read answers, then complete with the answer', async () => {
    let answer: (value: string[]) => void = () => undefined
    const { result } = renderHook(() => useReading(useQuery({ queryKey: ['one'], queryFn: () => new Promise<string[]>((resolve) => (answer = resolve)) })), { wrapper: wrapper(quiet()) })
    expect(result.current.status).toBe('loading')
    answer(['a'])
    await waitFor(() => expect(result.current).toEqual({ status: 'complete', value: ['a'] }))
  })

  it('is unreadable when the read fails with nothing read', async () => {
    const { result } = renderHook(() => useReading(useQuery({ queryKey: ['bad'], queryFn: () => Promise.reject(new Error('The node is down.')) })), { wrapper: wrapper(quiet()) })
    await waitFor(() => expect(result.current.status).toBe('unreadable'))
    expect(result.current).toMatchObject({ failures: [{ why: 'The node is down.' }] })
  })

  it('is the same object across renders while the read has not changed', async () => {
    const { result, rerender } = renderHook(() => useReading(useQuery({ queryKey: ['same'], queryFn: () => Promise.resolve(['a']) })), { wrapper: wrapper(quiet()) })
    await waitFor(() => expect(result.current.status).toBe('complete'))
    const before = result.current
    rerender()
    expect(result.current).toBe(before)
  })
})

describe('useReadings', () => {
  it('is partial while one of two reads has answered and the other has not, and complete once both have', async () => {
    let answerSecond: (value: string[]) => void = () => undefined
    const { result } = renderHook(
      () => {
        const results = useQueries({
          queries: [
            { queryKey: ['first'], queryFn: () => Promise.resolve(['a']) },
            { queryKey: ['second'], queryFn: () => new Promise<string[]>((resolve) => (answerSecond = resolve)) },
          ],
        })
        return useReadings([{ part: 'first', result: results[0]! }, { part: 'second', result: results[1]! }])
      },
      { wrapper: wrapper(quiet()) },
    )
    await waitFor(() => expect(result.current.status).toBe('partial'))
    expect(result.current).toMatchObject({ readSoFar: [{ part: 'first', value: ['a'] }], missing: [{ part: 'second', state: 'loading' }] })
    answerSecond(['b'])
    await waitFor(() => expect(result.current.status).toBe('complete'))
  })
})
