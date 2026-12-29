import type { ConversationListAnswer, ShownAgent } from '@/api/conversationAnswers'
import { foldText, wordsOf } from '@/shared/textMatch'
import { NO_PLACE, keysOf, type Choice, type PlaceOf } from './place'
import type { NodeSearch } from './useNodeSearch'

/** The choices that take in an agent of the list: one that takes in none (its team could not be read this time) is not one that can be seen or taken off, so it narrows nothing. */
export function choicesInForce(chosen: readonly Choice[], offered: readonly ShownAgent[], placeOf: PlaceOf = NO_PLACE): readonly Choice[] {
  const offeredKeys = new Set(offered.flatMap((agent) => keysOf(agent, placeOf(agent).above)))
  return chosen.filter((choice) => offeredKeys.has(choice.key))
}

/** The agents that are under any of the choices, in their order; all of them where nothing is chosen. */
export function agentsIn(agents: readonly ShownAgent[], chosen: readonly Choice[], placeOf: PlaceOf = NO_PLACE): readonly ShownAgent[] {
  if (chosen.length === 0) return agents
  const keys = new Set(chosen.map((choice) => choice.key))
  return agents.filter((agent) => keysOf(agent, placeOf(agent).above).some((key) => keys.has(key)))
}

/** The agents whose name or team's name holds every word typed (any case, width and spacing of the words), in their order. */
export function agentsNamed(agents: readonly ShownAgent[], query: string): readonly ShownAgent[] {
  const words = wordsOf(query)
  return agents.filter((agent) => {
    const haystack = foldText(`${agent.label} ${agent.teamLabel}`)
    return words.every((word) => haystack.includes(word))
  })
}

/**
 * The agents the search and the choices leave. With the node's search the words are the node's to match, and until it answers the rows stay as they were (`last`); a node that does
 * not search keeps the names-and-teams filter on this side.
 */
export function shownOf({ agents, search, isNodeSearch, query, last, keptTo }: {
  agents: readonly ShownAgent[]
  search: NodeSearch
  isNodeSearch: boolean
  query: string
  last: readonly ShownAgent[] | undefined
  keptTo: (agents: readonly ShownAgent[]) => readonly ShownAgent[]
}): readonly ShownAgent[] {
  if (!isNodeSearch) return keptTo(agentsNamed(agents, query))
  if (search.status === 'found') return keptTo(search.answer.agents)
  return keptTo(search.status === 'off' ? agents : last ?? agents)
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
