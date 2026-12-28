// The queries of a page that loads on demand, with the calls they make: both are fetched with the page, not with the script every page loads. A call added to such a page is added here, and the first script does not grow.
import { queryOptions } from '@tanstack/react-query'
import { outcomesCalls } from '../calls/outcomes'
import { ApiError, type ApiClient } from '../client'
import { POLL_MS } from '../queries'

/**
 * Whether a read ended in the node's refusal of the numbers to this viewer: 403 for anyone who is not the owner, 404 for an org that is not theirs. The answer is the same at every
 * read, so a window that comes back, a connection that returns, or a tab that is opened again does not ask again (a query that failed with no data is stale at once, so `staleTime`
 * cannot say it). A read that failed in another way, a node that is down for one, is asked again.
 */
const isNotRefused = (error: unknown): boolean => !(error instanceof ApiError && (error.status === 403 || error.status === 404))

export const outcomesQuery = (api: ApiClient, org: string, days: number) =>
  queryOptions({
    queryKey: ['outcomes', org, days],
    queryFn: () => api.calls(outcomesCalls).outcomes(org, days),
    staleTime: 2 * POLL_MS,
    refetchOnWindowFocus: (query) => isNotRefused(query.state.error),
    refetchOnReconnect: (query) => isNotRefused(query.state.error),
    retryOnMount: (query) => isNotRefused(query.state.error),
  })


export const NUMBER_HISTORY = 100

export const numberHistoryQuery = (api: ApiClient, org: string, kpi: string) =>
  queryOptions({ queryKey: ['number-history', org, kpi], queryFn: () => api.calls(outcomesCalls).numberHistory(org, kpi, NUMBER_HISTORY), staleTime: 0 })

export const readingsQuery = (api: ApiClient, org: string) =>
  queryOptions({
    queryKey: ['readings', org],
    queryFn: () => api.calls(outcomesCalls).readings(org),
    staleTime: 2 * POLL_MS,
    // The readings are the owner's, as the numbers are: a viewer refused them is not asked again when the window or the tab comes back.
    refetchOnWindowFocus: (query) => isNotRefused(query.state.error),
    refetchOnReconnect: (query) => isNotRefused(query.state.error),
    retryOnMount: (query) => isNotRefused(query.state.error),
  })

/** Keyed under the org's numbers, so that what makes them stale (a number entered) makes this stale too; `version` is the definition's, whose targets the answer is for. */
export const unitReadingsQuery = (api: ApiClient, org: string, unit: string, version: number) =>
  queryOptions({
    queryKey: ['outcomes', org, 'units', unit, version],
    queryFn: () => api.calls(outcomesCalls).unitReadings(org, unit),
    staleTime: 2 * POLL_MS,
    refetchOnWindowFocus: (query) => isNotRefused(query.state.error),
    refetchOnReconnect: (query) => isNotRefused(query.state.error),
    retryOnMount: (query) => isNotRefused(query.state.error),
  })
