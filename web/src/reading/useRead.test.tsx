import { QueryClient, QueryClientProvider } from '@tanstack/react-query'
import { renderHook, waitFor } from '@testing-library/react'
import type { ReactNode } from 'react'
import { useRead } from './useRead'

const wrapper = (client: QueryClient) =>
  function Wrapper({ children }: { children: ReactNode }) {
    return <QueryClientProvider client={client}>{children}</QueryClientProvider>
  }
const quiet = () => new QueryClient({ defaultOptions: { queries: { retry: false } } })
const read = (queryFn: () => Promise<{ items: string[]; isCut: boolean }>, cut = false) =>
  renderHook(() => useRead({ queryKey: ['read'], queryFn }, (answer) => (answer.isCut || cut ? [{ part: 'the rest', state: 'partial' as const }] : [])), { wrapper: wrapper(quiet()) })

describe('useRead', () => {
  it('is loading until the node answers', () => {
    const { result } = read(() => new Promise(() => undefined))
    expect(result.current).toStrictEqual({ status: 'loading' })
  })

  it('is complete for an answer that names no hole, empty or not', async () => {
    const { result } = read(() => Promise.resolve({ items: [], isCut: false }))
    await waitFor(() => expect(result.current).toStrictEqual({ status: 'complete', value: { items: [], isCut: false } }))
  })

  it('is partial for an answer that names a hole: what it holds is read so far', async () => {
    const { result } = read(() => Promise.resolve({ items: ['a'], isCut: true }))
    await waitFor(() => expect(result.current).toStrictEqual({ status: 'partial', readSoFar: { items: ['a'], isCut: true }, missing: [{ part: 'the rest', state: 'partial' }] }))
  })

  it('is unreadable when the read fails, and no hole is looked for in a failure', async () => {
    const { result } = read(() => Promise.reject(new Error('The node is down.')))
    await waitFor(() => expect(result.current.status).toBe('unreadable'))
  })

  it('is complete as it comes when no one asks for holes', async () => {
    const { result } = renderHook(() => useRead({ queryKey: ['plain'], queryFn: () => Promise.resolve(['a']) }), { wrapper: wrapper(quiet()) })
    await waitFor(() => expect(result.current).toStrictEqual({ status: 'complete', value: ['a'] }))
  })
})
