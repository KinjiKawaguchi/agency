import type { ShownAgent } from '@/api/conversationAnswers'
import type { PlaceOf, Unit } from '@/entities/agent-place'

export type { Place, PlaceOf, Unit } from '@/entities/agent-place'

export const NO_PLACE: PlaceOf = () => ({ above: undefined, also: [] })

export const orgKey = (org: string): string => JSON.stringify([org])
export const unitKey = (org: string, unit: string): string => JSON.stringify([org, unit])
export const agentKey = (agent: Pick<ShownAgent, 'org' | 'team' | 'talkWith'>): string => JSON.stringify([agent.org, agent.team, agent.talkWith])

/** Every line of the filter's tree that takes an agent in: its org, each unit above it, its team, and itself. */
export const keysOf = (agent: ShownAgent, above: readonly Unit[] = []): readonly string[] => [
  orgKey(agent.org),
  ...above.map((unit) => unitKey(agent.org, unit.id)),
  unitKey(agent.org, agent.team),
  agentKey(agent),
]

/** One thing the list is kept to, as its chip says it. */
export interface Choice {
  key: string
  name: string
  kind: 'org' | 'unit' | 'agent'
}
