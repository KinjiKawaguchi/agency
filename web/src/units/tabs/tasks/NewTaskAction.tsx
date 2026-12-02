import { useQuery } from '@tanstack/react-query'
import { lazy, Suspense, useMemo, useState } from 'react'
import { useApi } from '../../../api/context'
import { ticketsQuery } from '../../../api/queries'
import { useI18n } from '../../../i18n'
import { IconButton } from '../../../icons/IconButton'
import { useCreateTicket } from '../../../tickets/useCreateTicket'
import { useTicketsAccess } from '../../../tickets/useTicketsAccess'
import { tasksOfUnit, teamsOfUnit } from '../../unitTasks'
import { treeOf } from '../../unitModel'
import type { TabProps } from '..'
import { creatableOf } from './taskModel'
import '../../../i18n/areas/unitTasks'

const NewTaskSheet = lazy(() => import('./NewTaskSheet').then((module) => ({ default: module.NewTaskSheet })))

/** The action once the viewer may make a task and the node has answered: only here is anything to ask for known. */
function NewTaskButton({ org, chart, unit }: TabProps) {
  const { t } = useI18n()
  const api = useApi()
  const { isAvailable } = useCreateTicket()
  const [isAsking, setIsAsking] = useState(false)
  const read = useQuery(ticketsQuery(api, org))
  const creatable = useMemo(() => (read.data === undefined ? [] : creatableOf(tasksOfUnit(read.data, teamsOfUnit(treeOf(chart), unit)).teams)), [read.data, chart, unit])
  // Drawn only where the node lists the capability `createTicket` and a team of the unit gave a place for a task; until the node has answered, and when it cannot, there is nothing to offer.
  if (!isAvailable || creatable.length === 0) return null
  const teamName = (team: string): string => chart.units.find((one) => one.id === team)?.label ?? team
  return (
    <>
      <IconButton icon="add" label={t.unitTasks.newTask.open} onClick={() => setIsAsking(true)} />
      <Suspense fallback={null}>
        {isAsking ? <NewTaskSheet creatable={creatable} org={org} teamName={teamName} onClose={() => setIsAsking(false)} /> : null}
      </Suspense>
    </>
  )
}

/**
 * The action 「新しいタスク」 in the head of a unit's page, to the right of the tabs, whichever tab is shown (`UNIT_ACTIONS`, units/tabs/index.ts). It is gated as the tasks are
 * (`useTicketsAccess`): a guest, a node without the capability `tickets`, and a viewer the node answers 403 or 404 get nothing drawn.
 */
export default function NewTaskAction(props: TabProps) {
  const access = useTicketsAccess()
  if (access.status !== 'available' || !access.orgs.includes(props.org)) return null
  return <NewTaskButton {...props} />
}
