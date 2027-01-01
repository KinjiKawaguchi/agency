import { QueryClientProvider } from '@tanstack/react-query'
import { renderHook, waitFor } from '@testing-library/react'
import type { ReactNode } from 'react'
import { createApiClient } from '@/api/client'
import { ApiProvider } from '@/api/context'
import { TEAM_KEY } from '@/api/queries'
import { createQueryClient } from '@/api/queryClient'
import { createTestNode } from '@/test/testDevice'
import { useTeams, useTeamStates } from './useTeams'

// Whose kept answers the outbox knows: nobody's until it has read who the viewer is.
const outbox = vi.hoisted(() => ({ knows: (_account: string): boolean => false }))
vi.mock('@/entities/outbox/@x/team', () => ({
  useOutbox: () => ({ hiddenKeys: new Set(), moves: [], isReadFor: (account: string) => outbox.knows(account) }),
}))

const node = createTestNode()

function show() {
  const queryClient = createQueryClient()
  const api = createApiClient((request) => node.handle(request))
  const wrapper = ({ children }: { children: ReactNode }) => (
    <QueryClientProvider client={queryClient}>
      <ApiProvider client={api}>{children}</ApiProvider>
    </QueryClientProvider>
  )
  const hook = renderHook(() => ({ teams: useTeams(), states: useTeamStates() }), { wrapper })
  const areRead = (): boolean => {
    const reads = queryClient.getQueryCache().findAll({ queryKey: TEAM_KEY })
    return reads.length > 0 && reads.every((read) => read.state.status === 'success')
  }
  return { ...hook, areRead }
}

describe('the teams of a viewer', () => {
  it('are read, and not given, while the outbox does not know what it keeps for the viewer', async () => {
    outbox.knows = () => false
    const { result, rerender, areRead } = show()
    await waitFor(() => expect(areRead()).toBe(true))
    rerender()
    expect(result.current.teams).toMatchObject({ teams: [], reported: [], isLoading: true, error: null })
    const states = result.current.states.orgs.flatMap(({ teams }) => teams.map(({ state }) => state.status))
    expect(states.length).toBeGreaterThan(0)
    expect(new Set(states)).toEqual(new Set(['loading']))
  })

  it('are given, with no read more, once the outbox knows it for this very account', async () => {
    const asked: string[] = []
    outbox.knows = (account) => {
      asked.push(account)
      return true
    }
    const { result, areRead } = show()
    await waitFor(() => expect(areRead()).toBe(true))
    await waitFor(() => expect(result.current.teams.isLoading).toBe(false))
    expect(result.current.teams.teams.length).toBeGreaterThan(0)
    expect(result.current.states.orgs.flatMap(({ teams }) => teams.map(({ state }) => state.status))).not.toContain('loading')
    expect(new Set(asked)).toEqual(new Set([result.current.teams.me?.account.id]))
  })
})
