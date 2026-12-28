import { QueryClient, QueryClientProvider } from '@tanstack/react-query'
import { renderHook, waitFor } from '@testing-library/react'
import type { ReactNode } from 'react'
import type { TabProps } from '..'
import { createApiClient } from '@/api/client'
import { ApiProvider } from '@/api/context'
import { createTestNode } from '@/test/testDevice'
import { useResultsAccess } from './useResultsAccess'

type Mode = 'answers' | 'hangs' | 503 | 403

/** The hook on a node whose answer to the org's numbers is whatever `mode.current` says, changed between reads. */
function probe(initial: Mode) {
  const mode = { current: initial }
  const node = createTestNode({ chart: 'sample', outcomes: true, now: new Date('2026-11-24T12:00:00Z') })
  const api = createApiClient((request) => {
    if (!new URL(request.url, 'http://mock.local').pathname.endsWith('/outcomes')) return node.handle(request)
    if (mode.current === 'hangs') return new Promise<Response>(() => undefined)
    if (mode.current === 'answers') return node.handle(request)
    return Promise.resolve(Response.json({ error: 'fixture' }, { status: mode.current }))
  })
  const client = new QueryClient({ defaultOptions: { queries: { retry: false } } })
  const wrapper = ({ children }: { children: ReactNode }) => (
    <ApiProvider client={api}>
      <QueryClientProvider client={client}>{children}</QueryClientProvider>
    </ApiProvider>
  )
  const hook = renderHook((org: string) => useResultsAccess({ org } as TabProps), { wrapper, initialProps: 'acme' })
  const readAgain = (next: Mode) => {
    mode.current = next
    void client.refetchQueries({ queryKey: ['outcomes'] })
  }
  return { ...hook, readAgain }
}

describe('whether the viewer has the org’s numbers', () => {
  it('is being decided while the node has not answered, and available once it has', async () => {
    const waiting = probe('hangs')
    expect(waiting.result.current).toBe('loading')
    const { result } = probe('answers')
    await waitFor(() => expect(result.current).toBe('available'))
  })

  it('keeps them when the read failed for a reason that is not a refusal, also while it is read again', async () => {
    const { result, readAgain } = probe(503)
    await waitFor(() => expect(result.current).toBe('available'))
    readAgain('hangs')
    await new Promise((settle) => setTimeout(settle, 30))
    expect(result.current).toBe('available')
  })

  it('has none for a viewer the node refuses (403), and gives it back once the numbers come', async () => {
    const { result, readAgain } = probe(403)
    await waitFor(() => expect(result.current).toBe('none'))
    readAgain('answers')
    await waitFor(() => expect(result.current).toBe('available'))
  })

  it('takes them away when a later read is refused, and does not give it back while the next is asked', async () => {
    const { result, readAgain } = probe('answers')
    await waitFor(() => expect(result.current).toBe('available'))
    readAgain(403)
    await waitFor(() => expect(result.current).toBe('none'))
    readAgain('hangs')
    await new Promise((settle) => setTimeout(settle, 30))
    expect(result.current).toBe('none')
  })

  it('does not carry the refusal of one org over to another that has not been answered', async () => {
    const { result, readAgain, rerender } = probe(403)
    await waitFor(() => expect(result.current).toBe('none'))
    readAgain('hangs')
    rerender('other')
    expect(result.current).toBe('loading')
  })
})
