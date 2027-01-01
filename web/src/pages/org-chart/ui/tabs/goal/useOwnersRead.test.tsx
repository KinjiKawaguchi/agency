import { QueryClient, QueryClientProvider } from '@tanstack/react-query'
import { act, renderHook, waitFor } from '@testing-library/react'
import type { ReactNode } from 'react'
import { ApiError } from '@/api/errors'
import { useOwnersRead } from './useOwnersRead'

/** The hook on a read whose next answer is whatever `next` gives; `readAgain` asks once more. */
function probe(first: () => Promise<string[]>) {
  const queries = new QueryClient({ defaultOptions: { queries: { retry: false } } })
  const source = { next: first }
  const wrapper = ({ children }: { children: ReactNode }) => <QueryClientProvider client={queries}>{children}</QueryClientProvider>
  const holes = (answer: string[]) => answer.filter((one) => one === 'silent').map((part) => ({ part, state: 'unreadable' as const }))
  const { result } = renderHook(() => useOwnersRead({ queryKey: ['numbers'], queryFn: () => source.next() }, holes), { wrapper })
  const readAgain = (next: () => Promise<string[]>) => {
    source.next = next
    return act(async () => { await queries.refetchQueries({ queryKey: ['numbers'] }) })
  }
  return { result, readAgain, readAt: () => queries.getQueryState(['numbers'])?.dataUpdatedAt }
}
const gives = (...answer: string[]) => () => Promise.resolve(answer)
const fails = (error: Error) => () => Promise.reject(error)

describe('a read of numbers that are the owner’s alone', () => {
  it('is neither refused nor kept while it is asked and once it is answered', async () => {
    const { result } = probe(gives('a'))
    expect(result.current).toMatchObject({ reading: { status: 'loading' }, isRefused: false, keptFrom: undefined })
    await waitFor(() => expect(result.current).toMatchObject({ reading: { status: 'complete', value: ['a'] }, isRefused: false, keptFrom: undefined }))
  })

  it.each([403, 404])('is refused when the first answer is %s, and when a later one is, with an answer held', async (status) => {
    const refusal = new ApiError('not yours', status)
    const first = probe(fails(refusal))
    await waitFor(() => expect(first.result.current).toMatchObject({ isRefused: true, keptFrom: undefined }))
    const later = probe(gives('a'))
    await waitFor(() => expect(later.result.current.reading.status).toBe('complete'))
    await later.readAgain(fails(refusal))
    await waitFor(() => expect(later.result.current).toMatchObject({ isRefused: true, keptFrom: undefined }))
  })

  it('has nothing kept when it failed for another reason with no answer before', async () => {
    const { result } = probe(fails(new ApiError('down', 500)))
    await waitFor(() => expect(result.current).toMatchObject({ reading: { status: 'unreadable' }, isRefused: false, keptFrom: undefined }))
  })

  it.each([['a whole answer', ['a'], 'complete'], ['an answer with holes', ['a', 'silent'], 'partial']])('keeps %s, and when it was read, where a later read failed for another reason', async (_, answer, status) => {
    const { result, readAgain, readAt } = probe(gives(...answer))
    await waitFor(() => expect(result.current).toMatchObject({ reading: { status }, keptFrom: undefined }))
    const at = readAt()
    await readAgain(fails(new Error('no connection')))
    await waitFor(() => expect(result.current).toMatchObject({ reading: { status }, isRefused: false, keptFrom: at }))
  })
})
