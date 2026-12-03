import { lazy, Suspense } from 'react'
// reading-exception(2027-01-31, #1733): read with the query's own result, not yet through the reading type
import { useQuery } from '@tanstack/react-query'
import type { TabProps } from '..'
import type { UnitBudgets } from '../../../api/clientApi'
import { ApiError } from '../../../api/errors'
import { useApi } from '../../../api/context'
import { aboutQuery, meQuery, POLL_MS } from '../../../api/queries'
import { Loading, Skeleton } from '../../../shared/Skeleton'
import { canChangeBudget } from './budgetChangeAccess'

const OwnerBudgetActions = lazy(() => import('./OwnerBudgetActions'))

export function BudgetActions(props: TabProps & { budgets: UnitBudgets }) {
  const api = useApi()
  const { data: about } = useQuery(aboutQuery(api))
  const supported = about?.capabilities.includes('unitBudgetChanges') === true
  const me = useQuery({ ...meQuery(api), enabled: supported, retry: false,
    refetchInterval: query => refused(query.state.error) ? false : POLL_MS,
  })
  return supported && !refused(me.error) && canChangeBudget(me.data, props.org) ? <Suspense fallback={<Loading><Skeleton kind="short" /></Loading>}><OwnerBudgetActions {...props} /></Suspense> : null
}


const refused = (error: unknown) => error instanceof ApiError && (error.status === 403 || error.status === 404)
