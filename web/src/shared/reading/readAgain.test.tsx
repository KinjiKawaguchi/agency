import { readdirSync, readFileSync } from 'node:fs'
import { join, relative } from 'node:path'
import { QueryClient, QueryClientProvider, useQuery } from '@tanstack/react-query'
import { act, renderHook, waitFor } from '@testing-library/react'
import type { ReactNode } from 'react'
import { readAgain } from './readAgain'
import { useRead } from './useRead'

const wrapper = (client: QueryClient) =>
  function Wrapper({ children }: { children: ReactNode }) {
    return <QueryClientProvider client={client}>{children}</QueryClientProvider>
  }

describe('readAgain', () => {
  it('shows a read that failed with nothing read as not read yet, at once, and then its answer', async () => {
    let answer: ((value: string[]) => void) | undefined
    let isDown = true
    const read = () => (isDown ? Promise.reject(new Error('The node is down.')) : new Promise<string[]>((resolve) => (answer = resolve)))
    const client = new QueryClient({ defaultOptions: { queries: { retry: false } } })
    const { result } = renderHook(() => useRead({ queryKey: ['asked'], queryFn: read }), { wrapper: wrapper(client) })
    await waitFor(() => expect(result.current.status).toBe('unreadable'))
    isDown = false
    act(() => void readAgain(client, ['asked']))
    await waitFor(() => expect(result.current).toEqual({ status: 'loading' }))
    act(() => answer?.(['a']))
    await waitFor(() => expect(result.current).toEqual({ status: 'complete', value: ['a'] }))
  })

  it('asks at once while a poll of the failed read waits for its retry, and shows it as not read yet', async () => {
    let isDown = true
    let asked = 0
    const read = () => (++asked, isDown ? Promise.reject(new Error('The node is down.')) : new Promise<string[]>(() => undefined))
    // The first read fails after a quick retry; a poll's read then waits 10 s for its retry: without the reset, it would stay pending, its failure shown, for all of the test.
    const client = new QueryClient({ defaultOptions: { queries: { retry: 1, retryDelay: () => (asked <= 2 ? 10 : 10_000) } } })
    const { result } = renderHook(() => useRead({ queryKey: ['polled'], queryFn: read, refetchInterval: 50 }), { wrapper: wrapper(client) })
    await waitFor(() => expect(result.current.status).toBe('unreadable'))
    await waitFor(() => expect(client.getQueryState(['polled'])).toMatchObject({ status: 'pending', error: null, fetchFailureCount: 1 }))
    expect(result.current.status).toBe('unreadable')
    isDown = false
    act(() => void readAgain(client, ['polled']))
    await waitFor(() => expect(result.current).toEqual({ status: 'loading' }))
    expect(client.getQueryState(['polled'])).toMatchObject({ fetchStatus: 'fetching', fetchFailureCount: 0 })
  })

  it('leaves a read under the key that has an answer as it is, and does not ask it again', async () => {
    let asked = 0
    const client = new QueryClient({ defaultOptions: { queries: { retry: false } } })
    const { result } = renderHook(() => useQuery({ queryKey: ['kept', 1], queryFn: () => Promise.resolve([`answer ${String(++asked)}`]) }), { wrapper: wrapper(client) })
    await waitFor(() => expect(result.current.data).toEqual(['answer 1']))
    await act(() => readAgain(client, ['kept']))
    expect(result.current.data).toEqual(['answer 1'])
    expect(asked).toBe(1)
  })
})

// A read that a screen reads with `useRead` is asked again from its button with `readAgain`: a refetch or an invalidation of it is the same to TanStack as a poll, and
// `useReading` keeps the failure shown through it, so the button would seem to do nothing. Only the button that asks a failed read again is held to it: a
// screen that reads a list again after it changed it (a write's `onSettled`, a setting turned on) refreshes data it has, which `readAgain` leaves alone.
const SOURCE = join(process.cwd(), 'src')
const isSource = (name: string): boolean => /\.(ts|tsx)$/.test(name) && !/\.test\.(ts|tsx)$/.test(name)
function sources(dir: string): string[] {
  return readdirSync(dir, { withFileTypes: true }).flatMap((entry) => (entry.isDirectory() ? sources(join(dir, entry.name)) : isSource(entry.name) ? [join(dir, entry.name)] : []))
}
const ASKS_AGAIN = /\b(?:invalidateQueries|refetchQueries|resetQueries)\(|\.refetch\(/
const IS_RETRY = /\bon(?:Retry|TryAgain)=|\.(?:tryAgain|readAgain|retry)\b/
const asksAgainToRetry = (line: string): boolean => ASKS_AGAIN.test(line) && IS_RETRY.test(line)

describe('the screens that read with useRead', () => {
  const readers = sources(SOURCE).filter((file) => /import \{[^}]*\buseRead(?:Detail)?\b[^}]*\} from '@\/shared\/reading'/.test(readFileSync(file, 'utf8')) && !file.startsWith(join(SOURCE, 'shared', 'reading')))

  it('are found: the rule below is not empty', () => {
    const found = readers.map((file) => relative(SOURCE, file))
    expect(found).toContain(join('pages', 'org-chart', 'ui', 'tabs', 'tasks', 'AimProperty.tsx'))
    // A page names what is outside its folder from `src/`, as `@/…`.
    expect(found).toContain(join('pages', 'settings', 'ui', 'node', 'nodeRow.tsx'))
  })

  it('ask again only with readAgain', () => {
    const found = readers.flatMap((file) =>
      readFileSync(file, 'utf8')
        .split('\n')
        .flatMap((line, index) => (asksAgainToRetry(line) ? [`${relative(SOURCE, file)}:${String(index + 1)} ${line.trim()}`] : [])),
    )
    expect(found).toEqual([])
  })

  it('would be found asking again another way', () => {
    expect(asksAgainToRetry('<button onClick={() => void queryClient.invalidateQueries({ queryKey })}>{text.readAgain}</button>')).toBe(true)
    expect(asksAgainToRetry('onTryAgain={() => void client.refetchQueries({ queryKey })}')).toBe(true)
    expect(asksAgainToRetry('onRetry={() => void read.refetch()}')).toBe(true)
    expect(asksAgainToRetry('<button onClick={() => void client.resetQueries({ queryKey })}>{words.retry}</button>')).toBe(true)
    expect(asksAgainToRetry('onClick={() => void readAgain(queryClient, definition.queryKey)}>{text.readAgain}</button>')).toBe(false)
  })

  it('leave alone a read asked again because the screen changed what it reads', () => {
    expect(asksAgainToRetry('onSettled: () => queryClient.invalidateQueries({ queryKey: DESTINATIONS_KEY }),')).toBe(false)
    expect(asksAgainToRetry('void queryClient.invalidateQueries({ queryKey: DESTINATIONS_KEY })')).toBe(false)
  })
})
