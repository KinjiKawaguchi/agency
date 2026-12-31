import { QueryClient, QueryClientProvider } from '@tanstack/react-query'
import { renderHook } from '@testing-library/react'
import type { PropsWithChildren } from 'react'
import { createApiClient, type ApiClient } from '@/api/client'
import { ApiProvider } from '@/api/context'
import { meQuery } from '@/api/queries'
import { sampleTeamView } from '@/api/teamview'
import { openItems } from '@/entities/request'
import { createTestNode } from '@/test/testDevice'
import { teamOf } from '@/test/views'
import { useCheckAnswer } from './useCheckAnswer'

async function answerCheck(read: ApiClient['teamSnapshot']) {
  const node = createTestNode()
  const api = createApiClient(node.handle)
  const me = await api.me()
  const client = new QueryClient()
  client.setQueryData(meQuery(api).queryKey, me)
  vi.spyOn(api, 'teamSnapshot').mockImplementation(read)
  const wrapper = ({ children }: PropsWithChildren) => (
    <QueryClientProvider client={client}><ApiProvider client={api}>{children}</ApiProvider></QueryClientProvider>
  )
  const [item] = openItems([teamOf(sampleTeamView)])
  if (item === undefined) throw new Error('No request in the sample team')
  const { result } = renderHook(() => useCheckAnswer()(item), { wrapper })
  return () => result.current(me)
}

it('lets the shown answer proceed when the node cannot be read', async () => {
  const read = vi.fn().mockRejectedValue(new TypeError('The connection is out'))
  const check = await answerCheck(read)
  await expect(check()).resolves.toBeUndefined()
  expect(read).toHaveBeenCalledOnce()
})

it('lets the shown answer proceed after three seconds without a reply', async () => {
  const read = vi.fn<ApiClient['teamSnapshot']>(() => new Promise(() => {}))
  const check = await answerCheck(read)
  vi.useFakeTimers()
  try {
    const proceed = vi.fn()
    void check().then(proceed)
    await vi.advanceTimersByTimeAsync(2_999)
    expect(proceed).not.toHaveBeenCalled()
    await vi.advanceTimersByTimeAsync(1)
    expect(proceed).toHaveBeenCalledOnce()
    expect(read.mock.calls[0]?.[3]?.aborted).toBe(true)
  } finally {
    vi.useRealTimers()
  }
})
