import type { ShownAgent } from '@/api/conversationAnswers'

export interface Unit {
  id: string
  label: string
}

/** Where an agent stands in its org: the units above its team, from the top, and the units it heads without sitting in them. */
export interface Place {
  /** Nothing where the chart is not read or does not have the team. */
  above: readonly Unit[] | undefined
  also: readonly string[]
}

export type PlaceOf = (agent: ShownAgent) => Place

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
