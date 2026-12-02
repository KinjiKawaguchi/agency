import type { ShownAgent } from '../api/conversationAnswers'

/** What narrows the list of agents: words in a name or a team's name, and the teams chosen. Nothing chosen narrows nothing. */
export interface AgentFilter {
  query: string
  /** The keys of the chosen teams (`teamKeyOf`). */
  teams: ReadonlySet<string>
}

export const NO_FILTER: AgentFilter = { query: '', teams: new Set() }

/** A team of an agent, apart from another org's team of the same name. */
export const teamKeyOf = (agent: Pick<ShownAgent, 'org' | 'team'>): string => `${agent.org}/${agent.team}`

export interface TeamChoice {
  key: string
  label: string
}

/** The teams the agents are in, in the order they first appear; a label two teams share is told apart by its org. */
export function teamChoices(agents: readonly ShownAgent[]): TeamChoice[] {
  const seen = new Map<string, ShownAgent>()
  for (const agent of agents) if (!seen.has(teamKeyOf(agent))) seen.set(teamKeyOf(agent), agent)
  const all = [...seen.values()]
  const isShared = (agent: ShownAgent): boolean => all.some((other) => other !== agent && other.teamLabel === agent.teamLabel)
  return all.map((agent) => ({ key: teamKeyOf(agent), label: isShared(agent) ? `${agent.teamLabel} (${agent.org})` : agent.teamLabel }))
}

const fold = (text: string): string => text.normalize('NFKC').toLocaleLowerCase()

/** The agents the filter leaves, in their order: a name or a team's name holds every word typed (any case, width and spacing of the words), and the team is one of those chosen. */
export function filterAgents(agents: readonly ShownAgent[], filter: AgentFilter): ShownAgent[] {
  const words = fold(filter.query).split(/\s+/).filter((word) => word !== '')
  return agents.filter((agent) => {
    if (filter.teams.size > 0 && !filter.teams.has(teamKeyOf(agent))) return false
    const haystack = fold(`${agent.label} ${agent.teamLabel}`)
    return words.every((word) => haystack.includes(word))
  })
}

/** How many agents, and how many of them wait for a reply: numbers the node gave about the agents it listed. */
export const countsOf = (agents: readonly ShownAgent[]): { agents: number; waiting: number } => ({
  agents: agents.length,
  waiting: agents.filter((agent) => agent.isAwaitingReply).length,
})
