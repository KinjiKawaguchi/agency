import { renderHook } from '@testing-library/react'
import { useAgentStates } from './useAgentStates'

const teamOf = (team: string, runtimeName: string) => ({
  view: { org: 'acme', team, people: [{ id: runtimeName, state: 'working', since: undefined, status: '' }] },
  agentParties: new Map([[runtimeName, 'dev-lead']]),
})

vi.mock('@/entities/team/@x/presence', () => ({ useTeams: () => ({ teams: [teamOf('app', 'lead'), teamOf('web', 'chief')], isLoading: false }) }))

describe('what the teams say of an agent', () => {
  it('keeps the name of every team that gives one, by team, since a name is only the agent’s in its own team', () => {
    const { result } = renderHook(() => useAgentStates('acme'))
    expect(result.current.readings.get('dev-lead')?.teamNames).toEqual(
      new Map([
        ['acme/app', 'lead'],
        ['acme/web', 'chief'],
      ]),
    )
  })
})
