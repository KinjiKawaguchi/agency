import { lazy, Suspense } from 'react'
import type { TabProps } from '..'
import type { UnitBudgets } from '../../../api/clientApi'
import { ApiError } from '../../../api/errors'
import { useApi } from '../../../api/context'
import { aboutQuery, meQuery, POLL_MS } from '../../../api/queries'
import { completeOf } from '../../../reading/reading'
import { useRead } from '../../../reading/useRead'
import { useReadDetail } from '../../../reading/useReadDetail'
import { Loading, Skeleton } from '../../../shared/Skeleton'
import { canChangeBudget } from './budgetChangeAccess'

const OwnerBudgetActions = lazy(() => import('./OwnerBudgetActions'))

export function BudgetActions(props: TabProps & { budgets: UnitBudgets }) {
  const api = useApi()
  const about = completeOf(useRead(aboutQuery(api)))
  const supported = about?.capabilities.includes('unitBudgetChanges') === true
  const { reading, failure } = useReadDetail({ ...meQuery(api), enabled: supported, retry: false,
    refetchInterval: query => refused(query.state.error) ? false : POLL_MS,
  })
  return supported && !refused(failure) && canChangeBudget(completeOf(reading), props.org) ? <Suspense fallback={<Loading><Skeleton kind="short" /></Loading>}><OwnerBudgetActions {...props} /></Suspense> : null
}


const refused = (error: unknown) => error instanceof ApiError && (error.status === 403 || error.status === 404)
