import { QueryClientProvider } from '@tanstack/react-query'
import { render, waitFor } from '@testing-library/react'
import { createApiClient } from '../api/client'
import { ApiProvider } from '../api/context'
import { createQueryClient } from '../app/queryClient'
import { createMockNode } from '../mock/node'
import { OutboxProvider } from './OutboxProvider'

/** The outbox alone over a mock node whose reads of `held` never answer, and the paths asked of it. */
function over(held: readonly string[] = []) {
  const node = createMockNode()
  const asked: string[] = []
  const client = createApiClient(async (request) => {
    const path = new URL(request.url, 'http://mock.local').pathname
    asked.push(path)
    return held.includes(path) ? new Promise<Response>(() => undefined) : node.handle(request)
  })
  render(
    <QueryClientProvider client={createQueryClient([])}>
      <ApiProvider client={client}>
        <OutboxProvider>
          <span />
        </OutboxProvider>
      </ApiProvider>
    </QueryClientProvider>,
  )
  return asked
}

describe('the log of decisions the outbox reads to see what the node holds', () => {
  it('is read once the viewer is known', async () => {
    const asked = over()
    await waitFor(() => expect(asked).toContain('/api/decisions'))
  })

  it('is not asked of the node while the viewer has not been read: a person with no seat may be refused it', async () => {
    const asked = over(['/api/me'])
    await waitFor(() => expect(asked).toContain('/api/me'))
    await new Promise((resolve) => setTimeout(resolve, 300))
    expect(asked).not.toContain('/api/decisions')
  })
})
