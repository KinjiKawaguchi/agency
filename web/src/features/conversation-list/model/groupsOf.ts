import type { ShownAgent } from '@/api/conversationAnswers'

/** The agents of the list in a group: those one has written with, and those one has not. */
export interface AgentGroup {
  kind: 'recent' | 'others'
  agents: readonly ShownAgent[]
}

const hasConversation = (agent: ShownAgent): boolean => agent.last !== undefined || agent.hit !== undefined

/** The list in its groups, each in the order the node gave; a group no agent is in is left out. */
export function groupsOf(agents: readonly ShownAgent[]): readonly AgentGroup[] {
  const groups: readonly AgentGroup[] = [
    { kind: 'recent', agents: agents.filter(hasConversation) },
    { kind: 'others', agents: agents.filter((agent) => !hasConversation(agent)) },
  ]
  return groups.filter((group) => group.agents.length > 0)
}
