import type { TabProps } from '..'
import { useApi } from '@/api/context'
import { aboutQuery } from '@/api/queries'
import { completeOf, type Reading } from '@/reading/reading'
import { useRead } from '@/reading/useRead'
import { ownSpendOf, spendOf, type OwnSpend } from './budgetModel'
import { fundingQuery } from './funding'
import { spendQuery } from './spend'
import { unitBudgetsQuery } from './unitBudgets'
import { useFundingAccess } from './useFundingAccess'

type Access = 'loading' | 'available' | 'none' | 'unknown'

function statusOf(read: Reading<{ status: 'available' | 'none' }>): Access {
  const answer = completeOf(read)
  if (answer !== undefined) return answer.status
  return read.status === 'loading' ? 'loading' : 'unknown'
}

/** Reuse the displayed parts' queries: the node decides access separately for each route and org. */
export function useBudgetParts({ org, chart, unit }: TabProps) {
  const api = useApi()
  const aboutReading = useRead(aboutQuery(api))
  const about = completeOf(aboutReading)
  const budgetOffered = about?.capabilities.includes('budget')
  const allocationOffered = about?.capabilities.includes('unitBudgets') === true && chart.units.some(child => child.parent === unit)
  const allocation = useRead({ ...unitBudgetsQuery(api, org), enabled: allocationOffered })
  const fundingOffered = about?.capabilities.includes('orgProgress')
  const spend = useRead({ ...spendQuery(api, org, chart, unit), enabled: budgetOffered === true })
  const owner = useFundingAccess(fundingOffered === true)
  // The owner probe is made only where the capability is offered, and stays `loading` elsewhere, so `available` and `unknown` say it is offered.
  const funding = useRead({ ...fundingQuery(api, org), enabled: owner === 'available' || owner === 'unknown' })
  const aboutAccess = aboutReading.status === 'loading' ? 'loading' : 'unknown'
  const spendAnswer = completeOf(spend)
  const spendAccess: Access = budgetOffered === undefined ? aboutAccess : budgetOffered ? statusOf(spend) : 'none'
  // The unit's own line stands only for a unit with a team, where the node offers the read and does not refuse it.
  const hasOwnLine = budgetOffered === true && spendAccess !== 'none' && chart.units.some(one => one.id === unit && one.team !== undefined)
  const own: OwnSpend | undefined = !hasOwnLine ? undefined
    : spendAnswer?.status === 'available' ? ownSpendOf(unit, spendAnswer.readings)
      : { state: spendAccess === 'loading' ? 'loading' : 'unread' }
  return {
    spend: spendAccess,
    funding: fundingOffered === undefined ? aboutAccess : !fundingOffered || owner === 'none' ? 'none' : owner === 'loading' ? 'loading' : statusOf(funding),
    amount: spendAnswer?.status === 'available' ? spendOf(spendAnswer.readings).amount : undefined,
    own,
    allocation: about === undefined ? aboutAccess : allocationOffered ? statusOf(allocation) : 'none',
    supported: about === undefined ? undefined : budgetOffered || fundingOffered || allocationOffered,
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
