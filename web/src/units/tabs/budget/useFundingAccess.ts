import { queryOptions } from '@tanstack/react-query'
import type { ApiClient } from '../../../api/client'
import { useApi } from '../../../api/context'
import { checked } from '../../../api/calls/transport'
import { at } from '../../../api/routes'
import { completeOf } from '../../../reading/reading'
import { useRead } from '../../../reading/useRead'
import { isNotReadable } from './access'
import { readFunding } from './fundingAnswers'

/** Probe the owner-only route once; the tab's progress reads check access again as they refresh. */
const accessQuery = (api: ApiClient) => queryOptions({
  queryKey: ['unit-budget-access'],
  queryFn: async () => {
    try {
      const raw = await api.calls(({ get }) => get<unknown>(at('GET /api/funding')))
      checked(readFunding)(raw)
      return 'available' as const
    } catch (error) {
      if (isNotReadable(error)) return 'none' as const
      throw error
    }
  },
  staleTime: Infinity,
  retry: false,
})

/** An outage does not mean no access: keep the tab reachable so its reads can explain the failure and offer retry. */
export function useFundingAccess(enabled = true): 'loading' | 'available' | 'none' | 'unknown' {
  const read = useRead({ ...accessQuery(useApi()), enabled })
  if (read.status === 'loading') return 'loading'
  return completeOf(read) ?? 'unknown'
}
