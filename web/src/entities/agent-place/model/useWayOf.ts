import { useApi } from '@/api/context'
import type { ShownAgent } from '@/api/conversationAnswers'
import { orgChartQuery } from '@/api/lazyQueries/chart'
import { alsoHeads, unitsAbove } from '@/api/chartWay'
import { completeOf } from '@/reading/reading'
import { useCapability } from '@/reading/useCapability'
import { useReadParts } from '@/reading/useReadParts'

export interface Unit {
  id: string
  label: string
}

/** A missing chart or team leaves the units above the agent unknown. */
export interface Place {
  above: readonly Unit[] | undefined
  also: readonly string[]
}

export type PlaceOf = (agent: ShownAgent) => Place

/**
 * Where each agent stands in its org, from the chart of every org of the list (`agents`). It is the read of the organization's page, so the two share one answer. The charts
 * are asked for only once the list is there, and only of a node that has them; one that was refused or failed is not asked for again because a conversation is opened. A chart that
 * is not read (yet, or at all) leaves the place unknown, which is shown by the team's name and is no failure of the list. Who may be written to, the order and the search do not
 * look at it.
 */
export function usePlaceOf(agents: readonly ShownAgent[] | undefined): PlaceOf {
  const api = useApi()
  const hasCharts = completeOf(useCapability('orgChart', { enabled: agents !== undefined })) === true
  const orgs = agents === undefined || !hasCharts ? [] : [...new Set(agents.map((agent) => agent.org))]
  const parts = useReadParts(orgs.map((org) => ({ ...orgChartQuery(api, org), retryOnMount: false })))
  return (agent) => {
    const part = parts[orgs.indexOf(agent.org)]
    const chart = part === undefined ? undefined : completeOf(part.reading)
    if (chart === undefined) return { above: undefined, also: [] }
    return { above: unitsAbove(chart, agent.team), also: agent.orgAgent === undefined ? [] : alsoHeads(chart, agent.orgAgent, agent.team) }
  }
}

/** The names from the top of the org down to the agent's team, where the chart leads to it from above. */
export function useWayOf(agents: readonly ShownAgent[] | undefined): (agent: ShownAgent) => readonly string[] | undefined {
  const placeOf = usePlaceOf(agents)
  return (agent) => {
    const { above } = placeOf(agent)
    // A team with nothing above it is said by its name alone. The team itself is named as the list names it, which is what the filter and the search go by.
    return above === undefined || above.length === 0 ? undefined : [...above.map((unit) => unit.label), agent.teamLabel]
  }
}
