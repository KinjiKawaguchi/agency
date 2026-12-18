// The queries of a page that loads on demand, with the calls they make: both are fetched with the page, not with the script every page loads. A call added to such a page is added here, and the first script does not grow.
import { queryOptions } from '@tanstack/react-query'
import { convergenceCalls } from '../calls/convergence'
import type { ApiClient } from '../client'
import { POLL_MS } from '../queries'

/** Which version of an org's definition each of its nodes holds, read again while the screen is open, so that a change arriving at a node is seen without a reload. */
export const convergenceQuery = (api: ApiClient, org: string) => queryOptions({ queryKey: ['convergence', org], queryFn: () => api.calls(convergenceCalls).orgConvergence(org), refetchInterval: POLL_MS })
