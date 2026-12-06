import { queryOptions } from '@tanstack/react-query'
import type { ApiClient } from '../../../api/client'
import type { OrgChart } from '../../../api/clientApi'
import { POLL_MS } from '../../../api/queries'
import { teamsOf } from './budgetModel'
import { isNotReadable } from './access'
import { budgetCalls } from '../../../api/calls/budget'

export const spendQuery = (api: ApiClient, org: string, chart: OrgChart, unit: string) => queryOptions({
  queryKey: ['unit-budget', org, chart.version, unit],
  queryFn: async () => {
    const readings = await Promise.all(teamsOf(chart, unit).map(async one => {
      try { return { unit: one, answer: await api.calls(budgetCalls).budget(org, one.id) } }
      catch (error) { return { unit: one, error: error instanceof Error ? error : new Error(String(error)) } }
    }))
    // An empty subtree has no spend region; this cache is scoped to the chart version.
    // Its absence is structural, not a refused read from the node.
    if (readings.length === 0 || readings.some(one => isNotReadable(one.error))) return { status: 'none' as const }
    if (readings.length > 0 && readings.every(one => one.answer === undefined)) throw readings[0]!.error
    return { status: 'available' as const, readings }
  },
  staleTime: query => query.state.data?.status === 'none' ? Infinity : POLL_MS,
  refetchInterval: query => query.state.data?.status === 'none' ? false : POLL_MS,
})
