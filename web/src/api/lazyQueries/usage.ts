// The queries of a page that loads on demand, with the calls they make: both are fetched with the page, not with the script every page loads. A call added to such a page is added here, and the first script does not grow.
import { queryOptions } from '@tanstack/react-query'
import type { ApiClient } from '../client'
import { usageCalls } from '../calls/usage'
import { POLL_MS } from '../queries'

export const usageQuery = (api: ApiClient, org: string, team: string, days: number) =>
  queryOptions({ queryKey: ['usage', org, team, days], queryFn: () => api.calls(usageCalls).usage(org, team, days), staleTime: 2 * POLL_MS })
