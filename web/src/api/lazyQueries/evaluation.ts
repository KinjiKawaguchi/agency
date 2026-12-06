// The queries of a page that loads on demand, with the calls they make: both are fetched with the page, not with the script every page loads. A call added to such a page is added here, and the first script does not grow.
import { queryOptions } from '@tanstack/react-query'
import { budgetCalls } from '../calls/budget'
import { evaluationCalls } from '../calls/evaluation'
import type { ApiClient } from '../client'
import { POLL_MS } from '../queries'
import { isStillReading } from '../stillReading'

/** How soon the evaluation asks again while a team is still being read. */
export const READING_AGAIN_MS = 5_000

export const evaluationQuery = (api: ApiClient, org: string, days: number) =>
  queryOptions({
    queryKey: ['evaluation', org, days],
    queryFn: () => api.calls(evaluationCalls).evaluation(org, days),
    staleTime: 2 * POLL_MS,
    // A team the node is still reading is asked for again by itself, until its numbers are in.
    refetchInterval: (query) => (query.state.data?.unavailable?.some((one) => isStillReading(one.reason)) === true ? (typeof query.meta?.evaluationReadingMs === 'number' ? query.meta.evaluationReadingMs : READING_AGAIN_MS) : false),
  })


/** A team's weekly budget as the node computes it. */
export const budgetQuery = (api: ApiClient, org: string, team: string) =>
  queryOptions({ queryKey: ['budget', org, team], queryFn: () => api.calls(budgetCalls).budget(org, team), staleTime: 2 * POLL_MS })


export const effortQuery = (api: ApiClient, org: string, days: number) =>
  queryOptions({ queryKey: ['effort', org, days], queryFn: () => api.calls(evaluationCalls).effort(org, days), staleTime: 2 * POLL_MS })
