import { QueryClient, QueryClientProvider } from '@tanstack/react-query'
import { renderHook, waitFor } from '@testing-library/react'
import type { ReactNode } from 'react'
import { createApiClient } from '../../../api/client'
import { ApiProvider } from '../../../api/context'
import { budgetFunding } from '../../../test/unitBudget'
import { useFundingAccess } from './useFundingAccess'

/** The hook on a node whose owner-only funding route answers as `answer` says. */
function probe(answer: () => Response | Promise<Response>, enabled = true) {
  const calls: string[] = []
  const api = createApiClient((request) => {
    calls.push(new URL(request.url).pathname)
    return Promise.resolve(answer())
  })
  const client = new QueryClient({ defaultOptions: { queries: { retry: false } } })
  const wrapper = ({ children }: { children: ReactNode }) => (
    <ApiProvider client={api}>
      <QueryClientProvider client={client}>{children}</QueryClientProvider>
    </ApiProvider>
  )
  return { ...renderHook(() => useFundingAccess(enabled), { wrapper }), calls }
}

describe('whether the viewer is the owner who reads the funding', () => {
  it('is available for the owner, and none for a viewer the node refuses or does not know (403, 404)', async () => {
    const owner = probe(() => Response.json(budgetFunding.funding))
    await waitFor(() => expect(owner.result.current).toBe('available'))
    for (const status of [403, 404]) {
      const refused = probe(() => Response.json({ error: 'fixture' }, { status }))
      await waitFor(() => expect(refused.result.current).toBe('none'))
    }
  })

  it('is not known when the node failed, which is not the same as no access', async () => {
    const { result } = probe(() => Response.json({ error: 'fixture' }, { status: 503 }))
    expect(result.current).toBe('loading')
    await waitFor(() => expect(result.current).toBe('unknown'))
  })

  it('asks nothing, and is being decided, when the node does not offer it', async () => {
    const { result, calls } = probe(() => Response.json(budgetFunding.funding), false)
    await new Promise((settle) => setTimeout(settle, 30))
    expect(result.current).toBe('loading')
    expect(calls).toEqual([])
  })
})
