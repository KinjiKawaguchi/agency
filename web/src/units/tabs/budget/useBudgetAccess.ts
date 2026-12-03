// reading-exception(2027-01-31, #1733): read with the query's own result, not yet through the reading type
import { useQuery, type UseQueryResult } from '@tanstack/react-query'
import type { TabProps } from '..'
import { useApi } from '../../../api/context'
import { aboutQuery } from '../../../api/queries'
import { spendOf } from './budgetModel'
import { fundingQuery } from './funding'
import { spendQuery } from './spend'
import { unitBudgetsQuery } from './unitBudgets'
import { useFundingAccess } from './useFundingAccess'

type Access = 'loading' | 'available' | 'none' | 'unknown'

function statusOf(read: UseQueryResult<{ status: 'available' | 'none' }>): Access {
  if (read.data !== undefined) return read.data.status
  return read.isPending ? 'loading' : 'unknown'
}

/** Reuse the displayed parts' queries: the node decides access separately for each route and org. */
export function useBudgetParts({ org, chart, unit }: TabProps) {
  const api = useApi()
  const about = useQuery(aboutQuery(api))
  const budgetOffered = about.data?.capabilities.includes('budget')
  const allocationOffered = about.data?.capabilities.includes('unitBudgets') === true && chart.units.some(child => child.parent === unit)
  const allocation = useQuery({ ...unitBudgetsQuery(api, org), enabled: allocationOffered })
  const fundingOffered = about.data?.capabilities.includes('orgProgress')
  const spend = useQuery({ ...spendQuery(api, org, chart, unit), enabled: budgetOffered === true })
  const owner = useFundingAccess(fundingOffered === true)
  const funding = useQuery({ ...fundingQuery(api, org), enabled: fundingOffered === true && (owner === 'available' || owner === 'unknown') })
  const aboutAccess = about.isPending ? 'loading' : 'unknown'
  return {
    spend: budgetOffered === undefined ? aboutAccess : budgetOffered ? statusOf(spend) : 'none',
    funding: fundingOffered === undefined ? aboutAccess : !fundingOffered || owner === 'none' ? 'none' : owner === 'loading' ? 'loading' : statusOf(funding),
    amount: spend.data?.status === 'available' ? spendOf(spend.data.readings).amount : undefined,
    allocation: about.data === undefined ? aboutAccess : allocationOffered ? statusOf(allocation) : 'none',
    supported: about.data === undefined ? undefined : budgetOffered || fundingOffered || allocationOffered,
  } as const
}

/** One readable part keeps the tab; outages keep a retry reachable. */
export function useBudgetAccess(props: TabProps): Access {
  const { spend, funding, allocation } = useBudgetParts(props)
  if ([spend, funding, allocation].includes('available')) return 'available'
  if ([spend, funding, allocation].includes('loading')) return 'loading'
  if ([spend, funding, allocation].includes('unknown')) return 'unknown'
  return 'none'
}
