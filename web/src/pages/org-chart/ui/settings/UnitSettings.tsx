import { lazy, Suspense, useId, useState } from 'react'
import { useApi } from '@/api/context'
import { ApiError } from '@/api/errors'
import { aboutQuery, meQuery, POLL_MS } from '@/api/queries'
import { useI18n } from '@/i18n'
import { IconButton } from '@/icons/IconButton'
import { completeOf } from '@/reading/reading'
import { useRead, useReadDetail } from '@/reading/useRead'
import { Loading, Skeleton } from '@/shared/Skeleton'
import type { TabProps } from '../tabs'
import { canChangeBudget } from '../tabs/budget/budgetChangeAccess'
import './settings.css'
import '@/i18n/areas/orgUnits'

const OwnerTalkCustody = lazy(() => import('./OwnerTalkCustody'))

const refused = (error: unknown) => error instanceof ApiError && (error.status === 403 || error.status === 404)

/** Whether the viewer may change who writes to a team's agents: only the owner on the org's root node, toward a node that takes the change, and for a unit that is a team. */
function useMayChangeTalk({ org, chart, unit }: TabProps): boolean {
  const api = useApi()
  const about = completeOf(useRead(aboutQuery(api)))
  const supported = about?.capabilities.includes('talkCustodyChanges') === true
  const isTeam = chart.units.some((one) => one.id === unit && one.team !== undefined)
  const { reading, failure } = useReadDetail({
    ...meQuery(api),
    enabled: supported && isTeam,
    retry: false,
    refetchInterval: (query) => (refused(query.state.error) ? false : POLL_MS),
  })
  return supported && isTeam && !refused(failure) && canChangeBudget(completeOf(reading), org)
}

/** The settings of a unit: a gear in its head that opens them under it. For a viewer who can change none of them there is no gear, and nothing says there is more. */
export default function UnitSettings(props: TabProps) {
  const { t } = useI18n()
  const [isOpen, setIsOpen] = useState(false)
  const id = useId()
  const label = props.chart.units.find((one) => one.id === props.unit)?.label
  if (!useMayChangeTalk(props) || label === undefined) return null
  return (
    <>
      <IconButton icon="settings" label={t.orgUnits.page.settings(label)} aria-expanded={isOpen} aria-controls={id} onClick={() => setIsOpen(!isOpen)} />
      <div id={id} className="unit-settings" hidden={!isOpen}>
        {isOpen ? (
          <Suspense fallback={<Loading><Skeleton kind="short" /></Loading>}>
            <OwnerTalkCustody {...props} />
          </Suspense>
        ) : null}
      </div>
    </>
  )
}
