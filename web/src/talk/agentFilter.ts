import type { ConversationListAnswer, ShownAgent } from '../api/conversationAnswers'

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

/** The agents the filter leaves, in their order (`offered` is the list the teams are chosen from: a search narrows the rows but not the teams to choose from): a name or a team's name holds every word typed (any case, width and spacing of the words), and the team is one of those chosen that the list still has. */
export function filterAgents(agents: readonly ShownAgent[], filter: AgentFilter, offered: readonly ShownAgent[] = agents): ShownAgent[] {
  const words = fold(filter.query).split(/\s+/).filter((word) => word !== '')
  // A team that no agent of the list is in any more (its node could not be read this time) is not one that can be chosen, so it narrows nothing: the chips and the choices are the list's.
  const teams = new Set(teamChoices(offered).filter((choice) => filter.teams.has(choice.key)).map((choice) => choice.key))
  return agents.filter((agent) => {
    if (teams.size > 0 && !teams.has(teamKeyOf(agent))) return false
    const haystack = fold(`${agent.label} ${agent.teamLabel}`)
    return words.every((word) => haystack.includes(word))
  })
}

/** How many agents, and how many of them wait for a reply: numbers the node gave about the agents it listed. */
export const countsOf = (agents: readonly ShownAgent[]): { agents: number; waiting: number } => ({
  agents: agents.length,
  waiting: agents.filter((agent) => agent.isAwaitingReply).length,
})

/**
 * The replies not read in the whole list, as the node counts them. It is the sum over every agent listed, not over what a search or a chosen team leaves, and only when the node gave a
 * number for every one of them (0 is a number) and every team was read: a partial sum is a lower bound, which must not look like the total. The head draws none for 0.
 */
export function totalUnread(list: ConversationListAnswer): number | undefined {
  if (list.unavailable.length > 0) return undefined
  const counts = list.agents.map((agent) => agent.unread)
  if (counts.length === 0 || !counts.every((count): count is number => count !== undefined)) return undefined
  return counts.reduce((sum, count) => sum + count, 0)
}
