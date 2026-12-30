import { lazy, Suspense, useEffect, useId, useRef, useState } from 'react'
import { createPortal } from 'react-dom'
import { useApi } from '@/api/context'
import { ApiError } from '@/api/errors'
import { aboutQuery, meQuery, POLL_MS } from '@/api/queries'
import { useI18n } from '@/i18n'
import { IconButton } from '@/icons/IconButton'
import { completeOf } from '@/reading/reading'
import { useRead, useReadDetail } from '@/reading/useRead'
import { Loading, Skeleton } from '@/shared/Skeleton'
import { askAgain } from '@/shared/lib/loading'
import { useSettings } from '../tree/Editable'
import type { TabProps } from '../tabs'
import { canChangeBudget } from '../tabs/budget/budgetChangeAccess'
import './settings.css'
import '@/i18n/areas/orgUnits'

const OwnerTalkCustody = lazy(() => askAgain(() => import('./OwnerTalkCustody')))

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

interface UnitSettingsProps extends TabProps {
  /** The place the head holds for the gear beside the unit's name; null until the head is drawn. */
  gearSlot: HTMLElement | null
}

/** A node without the draft route may still support its own talk settings. */
export function TalkSettings(props: TabProps) {
  const may = useMayChangeTalk(props)
  return may ? <OwnerTalkCustody {...props} /> : null
}

/** The settings of a unit: a gear beside its name that opens them under its bar. For a viewer who can change none of them there is no gear, and nothing says there is more. */
export default function UnitSettings({ gearSlot, ...props }: UnitSettingsProps) {
  const { t } = useI18n()
  const [isOpen, setIsOpen] = useState(false)
  const id = useId()
  const panel = useRef<HTMLDivElement>(null)
  // The bar stays while the page scrolls, so they may be opened from far below their place.
  useEffect(() => {
    if (isOpen) panel.current?.scrollIntoView?.({ block: 'nearest' })
  }, [isOpen])
  const may = useMayChangeTalk(props)
  const editing = useSettings(props.org, props.chart.shape)
  const label = props.chart.units.find((one) => one.id === props.unit)?.label
  // A viewer with no gear gives its place back (units.css).
  if (editing && label !== undefined && gearSlot) {
    return createPortal(<IconButton icon="settings" label={t.orgUnits.page.settings(label)}
      onClick={() => editing.choose(props.org, props.unit)} />, gearSlot)
  }
  if (!may || label === undefined) return gearSlot === null ? null : createPortal(<span className="unit-gear-none" />, gearSlot)
  const gear = <IconButton icon="settings" label={t.orgUnits.page.settings(label)} aria-expanded={isOpen} aria-controls={id} onClick={() => setIsOpen(!isOpen)} />
  return (
    <>
      {gearSlot === null ? null : createPortal(gear, gearSlot)}
      <div ref={panel} id={id} className="unit-settings" hidden={!isOpen}>
        {isOpen ? (
          <Suspense fallback={<Loading><Skeleton kind="short" /></Loading>}>
            <OwnerTalkCustody {...props} />
          </Suspense>
        ) : null}
      </div>
    </>
  )
}
