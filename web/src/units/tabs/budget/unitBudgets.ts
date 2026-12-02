import { queryOptions } from '@tanstack/react-query'
import type { ApiClient } from '../../../api/client'
import { checked } from '../../../api/calls/transport'
import { POLL_MS } from '../../../api/queries'
import { at } from '../../../api/routes'
import { isNotReadable } from './access'

/** Loaded with the budget tab. Org readers can read this route; funding's owner gate does not apply. */
export const unitBudgetsQuery = (api: ApiClient, org: string) => queryOptions({
  queryKey: ['unit-budgets', org],
  queryFn: async ({ signal }) => {
    try {
      const raw = await api.calls(({ get }) => get<unknown>(at('GET /api/orgs/{org}/budget', { org }), signal))
      const { readUnitBudgets } = await import('./unitBudgetAnswers')
      return { status: 'available' as const, data: checked((value: unknown) => readUnitBudgets(value, org))(raw) }
    } catch (error) {
      if (isNotReadable(error)) return { status: 'none' as const }
      throw error
    }
  },
  staleTime: query => query.state.data?.status === 'none' ? Infinity : POLL_MS,
  refetchInterval: query => query.state.data?.status === 'none' ? false : POLL_MS,
})
