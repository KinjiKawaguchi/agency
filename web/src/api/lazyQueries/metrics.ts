// The queries of a page that loads on demand, with the calls they make: both are fetched with the page, not with the script every page loads. A call added to such a page is added here, and the first script does not grow.
import { queryOptions } from '@tanstack/react-query'
import { metricsCalls } from '../calls/metrics'
import type { ApiClient } from '../client'
import { HOURS_UP_TO_DAYS } from '../metricsApi'
import { POLL_MS } from '../queries'

/** The buckets of each hour are asked for with the hours (up to 7 days), which is what the trend draws from; a longer range has no hours. */
export const metricsQuery = (api: ApiClient, days: number) =>
  queryOptions({ queryKey: ['metrics', days], queryFn: () => api.calls(metricsCalls).metrics(days, days <= HOURS_UP_TO_DAYS), staleTime: 2 * POLL_MS })
