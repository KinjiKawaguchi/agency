import { infiniteQueryOptions, QueryClient, QueryClientProvider } from '@tanstack/react-query'
import { act, renderHook, waitFor } from '@testing-library/react'
import type { ReactNode } from 'react'
import { useReadPages } from './useReadPages'

interface Page {
  items: string[]
  next: number | undefined
}

const wrapper = () => {
  const queries = new QueryClient({ defaultOptions: { queries: { retry: false } } })
  return { queries, Wrapper: ({ children }: { children: ReactNode }) => <QueryClientProvider client={queries}>{children}</QueryClientProvider> }
}

/** A read of pages that answers each page with `answer(pageParam)`. */
const pagesOf = (answer: (from: number) => Promise<Page>) =>
  infiniteQueryOptions({ queryKey: ['pages'], queryFn: ({ pageParam }) => answer(pageParam), initialPageParam: 0, getNextPageParam: (last) => last.next })

describe('a read in pages, as a reading', () => {
  it('is loading until the first page has come, not an empty list', () => {
    const { Wrapper } = wrapper()
    const { result } = renderHook(() => useReadPages(pagesOf(() => new Promise<Page>(() => undefined))), { wrapper: Wrapper })
    expect(result.current.reading).toStrictEqual({ status: 'loading' })
    expect(result.current.hasNextPage).toBe(false)
  })

  it('is complete with the pages read, and says whether there are more', async () => {
    const { Wrapper } = wrapper()
    const { result } = renderHook(() => useReadPages(pagesOf((from) => Promise.resolve(from === 0 ? { items: ['a'], next: 1 } : { items: ['b'], next: undefined }))), { wrapper: Wrapper })
    await waitFor(() => expect(result.current.reading).toStrictEqual({ status: 'complete', value: [{ items: ['a'], next: 1 }] }))
    expect(result.current.hasNextPage).toBe(true)
    act(() => result.current.fetchNextPage())
    await waitFor(() => expect(result.current.reading.status === 'complete' && result.current.reading.value.length).toBe(2))
    expect(result.current.hasNextPage).toBe(false)
    expect(result.current.moreFailure).toBeUndefined()
  })

  it('says a next page is being read while it is asked, and no longer once it has come', async () => {
    const { Wrapper } = wrapper()
    let release: (page: Page) => void = () => undefined
    const { result } = renderHook(() => useReadPages(pagesOf((from) => (from === 0 ? Promise.resolve({ items: ['a'], next: 1 }) : new Promise<Page>((resolve) => (release = resolve))))), { wrapper: Wrapper })
    await waitFor(() => expect(result.current.reading.status).toBe('complete'))
    expect(result.current.isFetchingNextPage).toBe(false)
    act(() => result.current.fetchNextPage())
    await waitFor(() => expect(result.current.isFetchingNextPage).toBe(true))
    act(() => release({ items: ['b'], next: undefined }))
    await waitFor(() => expect(result.current.isFetchingNextPage).toBe(false))
  })

  it('is unreadable when the first page failed, with the failure', async () => {
    const { Wrapper } = wrapper()
    const { result } = renderHook(() => useReadPages(pagesOf(() => Promise.reject(new Error('The node is down.')))), { wrapper: Wrapper })
    await waitFor(() => expect(result.current.reading.status).toBe('unreadable'))
    expect(result.current.reading.status === 'unreadable' && result.current.reading.failures[0]?.why).toBe('The node is down.')
    expect(result.current.moreFailure).toBeUndefined()
  })

  it('keeps the pages it has when a later page fails, and says that page failed', async () => {
    const { Wrapper } = wrapper()
    const { result } = renderHook(() => useReadPages(pagesOf((from) => (from === 0 ? Promise.resolve({ items: ['a'], next: 1 }) : Promise.reject(new Error('Page two is down.'))))), { wrapper: Wrapper })
    await waitFor(() => expect(result.current.reading.status).toBe('complete'))
    act(() => result.current.fetchNextPage())
    await waitFor(() => expect(result.current.moreFailure?.message).toBe('Page two is down.'))
    expect(result.current.reading.status).toBe('complete')
    expect(result.current.reading.status === 'complete' && result.current.reading.value).toStrictEqual([{ items: ['a'], next: 1 }])
    expect(result.current.hasNextPage).toBe(true)
  })
})
