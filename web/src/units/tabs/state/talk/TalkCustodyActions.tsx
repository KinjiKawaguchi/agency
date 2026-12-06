import { lazy, Suspense } from 'react'
import type { TabProps } from '../..'
import { ApiError } from '../../../../api/errors'
import { useApi } from '../../../../api/context'
import { aboutQuery, meQuery, POLL_MS } from '../../../../api/queries'
import { completeOf } from '../../../../reading/reading'
import { useRead, useReadDetail } from '../../../../reading/useRead'
import { Loading, Skeleton } from '../../../../shared/Skeleton'
import { canChangeBudget } from '../../budget/budgetChangeAccess'

const OwnerTalkCustody = lazy(() => import('./OwnerTalkCustody'))

/** The owner's control of who may write to a team's agents: shown only to the owner on the org's root node, toward a node that takes the change. */
export function TalkCustodyActions(props: TabProps) {
  const api = useApi()
  const about = completeOf(useRead(aboutQuery(api)))
  const supported = about?.capabilities.includes('talkCustodyChanges') === true
  const isTeam = props.chart.units.some(one => one.id === props.unit && one.team !== undefined)
  const { reading, failure } = useReadDetail({ ...meQuery(api), enabled: supported && isTeam, retry: false,
    refetchInterval: query => refused(query.state.error) ? false : POLL_MS,
  })
  const may = supported && isTeam && !refused(failure) && canChangeBudget(completeOf(reading), props.org)
  return may ? <Suspense fallback={<Loading><Skeleton kind="short" /></Loading>}><OwnerTalkCustody {...props} /></Suspense> : null
}

const refused = (error: unknown) => error instanceof ApiError && (error.status === 403 || error.status === 404)
