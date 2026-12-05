import { QueryClientProvider } from '@tanstack/react-query'
import { renderHook, waitFor } from '@testing-library/react'
import type { ReactNode } from 'react'
import { createApiClient } from '../api/client'
import { ApiProvider } from '../api/context'
import { createQueryClient } from '../app/queryClient'
import { createMockNode } from '../mock/node'
import { useConversationReadings } from './useConversationReadings'

function readingsOn(node: ReturnType<typeof createMockNode>) {
  const requests: string[] = []
  const client = createApiClient((request) => {
    requests.push(new URL(request.url).pathname)
    return node.handle(request)
  })
  const queryClient = createQueryClient([0, 0])
  const wrapper = ({ children }: { children: ReactNode }) => (
    <QueryClientProvider client={queryClient}>
      <ApiProvider client={client}>{children}</ApiProvider>
    </QueryClientProvider>
  )
  return { ...renderHook(() => useConversationReadings(false, undefined), { wrapper }), requests }
}

describe('the conversations read for what is new', () => {
  it('are none, and none is asked of the node, for a node that does not serve talk', async () => {
    const { result, requests } = readingsOn(createMockNode({ moreOrgs: false }))
    expect(result.current).toEqual({ wanted: [], answers: [] })
    await waitFor(() => expect(requests).toContain('/api/about'))
    await new Promise((settle) => setTimeout(settle, 100))
    expect(result.current).toEqual({ wanted: [], answers: [] })
    expect(requests.filter((path) => path.includes('/conversations'))).toEqual([])
  })
})
