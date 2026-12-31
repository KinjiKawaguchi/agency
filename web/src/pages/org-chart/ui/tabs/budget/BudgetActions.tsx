import { lazy, Suspense, type ReactNode } from 'react'
import type { TabProps } from '..'
import type { UnitBudgets } from '@/api/clientApi'
import { ApiError } from '@/api/errors'
import { useApi } from '@/api/context'
import { aboutQuery, meQuery, POLL_MS } from '@/api/queries'
import { completeOf } from '@/reading/reading'
import { useRead, useReadDetail } from '@/reading/useRead'
import { Loading, Skeleton } from '@/shared/Skeleton'
import { canChangeBudget } from './budgetChangeAccess'

const OwnerBudgetActions = lazy(() => import('./OwnerBudgetActions'))

/** The controls of a change of the unit's budget, to be put where the page wants them: all of them are nothing for a viewer who may not change it. */
export interface BudgetControls {
  /** What a change that waits says, and what a change that was made leaves over its budget. */
  notices: ReactNode
  /** The button that sets the budget, or edits it: at the end of the heading, or of the line that says that there is none. */
  change: ReactNode
}

/**
 * The state of changing a unit's budget, kept in one place for the part of the page it is put in: `children` is given the controls and draws the section, so that each control stands where
 * the page wants it and all of them share what a change leaves (the notice that it waits, the button that is disabled while it does). Only the owner gets controls; others get none.
 */
export function BudgetActions({ children, ...props }: TabProps & { budgets: UnitBudgets; children: (controls: BudgetControls) => ReactNode }) {
  const api = useApi()
  const about = completeOf(useRead(aboutQuery(api)))
  const supported = about?.capabilities.includes('unitBudgetChanges') === true
  const { reading, failure } = useReadDetail({ ...meQuery(api), enabled: supported, retry: false,
    refetchInterval: query => refused(query.state.error) ? false : POLL_MS,
  })
  if (!supported || refused(failure) || !canChangeBudget(completeOf(reading), props.org)) return <>{children({ notices: null, change: null })}</>
  // While the owner's controls load, the section is drawn whole with a bar where the button will be.
  return <Suspense fallback={<>{children({ notices: null, change: <Loading quiet><Skeleton kind="short" /></Loading> })}</>}><OwnerBudgetActions {...props}>{children}</OwnerBudgetActions></Suspense>
}


const refused = (error: unknown) => error instanceof ApiError && (error.status === 403 || error.status === 404)
