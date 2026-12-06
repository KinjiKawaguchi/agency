// The queries of a page that loads on demand, with the calls they make: both are fetched with the page, not with the script every page loads. A call added to such a page is added here, and the first script does not grow.
import { queryOptions } from '@tanstack/react-query'
import { chartCalls } from '../calls/chart'
import type { ApiClient } from '../client'
import { POLL_MS } from '../queries'

/** An org's chart of people and agents, as the node works it out. */
export const orgChartQuery = (api: ApiClient, org: string) => queryOptions({ queryKey: ['org-chart', org], queryFn: () => api.calls(chartCalls).orgChart(org), staleTime: 2 * POLL_MS })
