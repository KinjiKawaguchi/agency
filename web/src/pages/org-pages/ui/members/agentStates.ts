import type { OrgChart } from '@/api/clientApi'
import type { PersonState } from '@/api/teamview'
import type { Team } from '@/api/teams'
import { readAgents } from '@/entities/presence'

/** What an agent is doing, in the order it is always said in. */
export const AGENT_STATES = ['working', 'idle', 'away'] as const satisfies readonly PersonState[]
export type AgentState = (typeof AGENT_STATES)[number]
export type AgentFilter = AgentState | 'all'

/** The state of each agent of an org that the teams' views tell. One whose team was not read, or does not know it, has none: that is not the same as idle. */
export function statesOf(teams: readonly Team[], org: string): ReadonlyMap<string, AgentState> {
  return new Map([...readAgents(teams, org)].flatMap(([agent, { state }]) => (state === 'unknown' ? [] : [[agent, state] as const])))
}

/** The states that an agent of these charts is in: a filter for one that nobody is in would empty the list. */
export function statesIn(charts: readonly OrgChart[], teams: readonly Team[]): readonly AgentState[] {
  const had = new Set(charts.flatMap((chart) => {
    const states = statesOf(teams, chart.org)
    return chart.members.filter(({ kind }) => kind === 'agent').map(({ id }) => states.get(id))
  }))
  return AGENT_STATES.filter((state) => had.has(state))
}
