import { queryOptions } from '@tanstack/react-query'
import { isNotReadable } from './access'
import { POLL_MS } from '../../../api/queries'
import type { ApiClient } from '../../../api/client'
import { at } from '../../../api/routes'
import { checked } from '../../../api/calls/transport'
import { readBudgetFunding, type BudgetFunding } from './fundingAnswers'

/** The permitted funding overview and home thresholds share the progress answer and the client's authenticated transport. */
export async function fundingFor(api: ApiClient, org: string): Promise<BudgetFunding> {
  return api.calls(({ get }) => get<unknown>(at('GET /api/orgs/{org}/progress', { org }, { days: 7 }))).then(checked(readBudgetFunding))
}

/** A 403 or 404 is no access to the owner's numbers, as in outcomes: hide the region and stop automatic reads. */
export const fundingQuery = (api: ApiClient, org: string) => queryOptions({
  queryKey: ['unit-budget-funding', org],
  queryFn: async () => {
    try { return { status: 'available' as const, data: await fundingFor(api, org) } }
    catch (error) {
      if (isNotReadable(error)) return { status: 'none' as const }
      throw error
    }
  },
  staleTime: query => query.state.data?.status === 'none' ? Infinity : POLL_MS,
  refetchInterval: query => query.state.data?.status === 'none' ? false : POLL_MS,
})
