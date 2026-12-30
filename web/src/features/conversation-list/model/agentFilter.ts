import type { ShownAgent } from '@/api/conversationAnswers'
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
export function matchedOf({ agents, search, isNodeSearch, query, last }: {
  agents: readonly ShownAgent[]
  search: NodeSearch
  isNodeSearch: boolean
  query: string
  last: readonly ShownAgent[] | undefined
}): readonly ShownAgent[] {
  if (!isNodeSearch) return agentsNamed(agents, query)
  if (search.status === 'found') return search.answer.agents
  return search.status === 'off' ? agents : last ?? agents
}
