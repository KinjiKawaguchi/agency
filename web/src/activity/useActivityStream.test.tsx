import { renderHook, waitFor } from '@testing-library/react'
import type { ReactNode } from 'react'
import { createApiClient } from '../api/client'
import { ApiProvider } from '../api/context'
import { useActivityStream } from './useActivityStream'

const NOW = Date.parse('2026-11-26T10:00:00Z')
const TEAMS = [{ org: 'acme', team: 'app' }]

/** The `since` of every read of the activity that the node was asked for, in the order asked. */
function nodeAsked() {
  const asked: number[] = []
  const client = createApiClient((request) => {
    const url = new URL(request.url, 'http://mock.local')
    if (url.pathname.endsWith('/activity')) asked.push(Date.parse(url.searchParams.get('since') ?? ''))
    return Promise.resolve(Response.json({ org: 'acme', team: 'app', generatedAt: new Date(NOW).toISOString(), events: [], truncated: false }))
  })
  const wrapper = ({ children }: { children: ReactNode }) => <ApiProvider client={client}>{children}</ApiProvider>
  return { asked, wrapper }
}

describe('the activity of some teams, kept up to date', () => {
  beforeEach(() => {
    vi.spyOn(Date, 'now').mockReturnValue(NOW)
  })
  afterEach(() => vi.restoreAllMocks())

  it('reads the first hour at first', async () => {
    const { asked, wrapper } = nodeAsked()
    renderHook(() => useActivityStream(TEAMS), { wrapper })
    await waitFor(() => expect(asked).toHaveLength(1))
    expect(asked[0]).toBe(NOW - 3_600_000)
  })

  it('reads the window it is given at first, and not the hour', async () => {
    const { asked, wrapper } = nodeAsked()
    renderHook(() => useActivityStream(TEAMS, 600_000), { wrapper })
    await waitFor(() => expect(asked).toHaveLength(1))
    expect(asked[0]).toBe(NOW - 600_000)
  })

  it('reads again from the start of the new window when the window it is given changes', async () => {
    const { asked, wrapper } = nodeAsked()
    const { rerender } = renderHook(({ window }: { window: number }) => useActivityStream(TEAMS, window), { wrapper, initialProps: { window: 600_000 } })
    await waitFor(() => expect(asked).toHaveLength(1))
    rerender({ window: 7_200_000 })
    await waitFor(() => expect(asked).toHaveLength(2))
    expect(asked[1]).toBe(NOW - 7_200_000)
  })
})
