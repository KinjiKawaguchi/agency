import { lazy, Suspense, useMemo, useState } from 'react'
import type { TabProps } from '..'
import { useApi } from '../../../api/context'
import { ticketsQuery } from '../../../api/lazyQueries/tickets'
import { IconButton } from '../../../icons/IconButton'
import { useI18n } from '../../../i18n'
import { completeOf } from '../../../reading/reading'
import { useRead } from '../../../reading/useRead'
import { teamsOfUnit, treeOf } from '../../unitModel'
import { tasksOfUnit } from '../../unitTasks'
import { creatableOf, nodeOfTeam } from './taskModel'
import { useCanCreateTicket } from './useCanCreateTicket'
import '../../../i18n/areas/unitTasks'

// The sheet that asks for a new task is loaded when it is first asked for: it carries the signing and the outbox of a decision.
const NewTaskSheet = lazy(() => import('./NewTaskSheet').then((module) => ({ default: module.NewTaskSheet })))

/**
 * The action of a unit's page head that asks for a task (a plus in a circle), on every tab the viewer has: it is drawn once the owner's tickets are read (the tab's own read, shared with
 * it) and only where the node lists the capability `createTicket` and a team of the unit gave a place for one. Nothing stands in its place before that.
 */
export default function NewTaskHeadAction({ org, chart, unit }: TabProps) {
  const { t } = useI18n()
  const api = useApi()
  const canCreate = useCanCreateTicket()
  const [isAsking, setIsAsking] = useState(false)
  const answer = completeOf(useRead(ticketsQuery(api, org)))
  const creatable = useMemo(() => (answer === undefined ? [] : creatableOf(tasksOfUnit(answer, teamsOfUnit(treeOf(chart), unit)).teams, nodeOfTeam(chart))), [answer, chart, unit])
  if (answer === undefined || !canCreate || creatable.length === 0) return null
  const label = (team: string): string => chart.units.find((one) => one.id === team)?.label ?? team
  return (
    <>
      <IconButton icon="add" label={t.unitTasks.newTask.open} aria-haspopup="dialog" onClick={() => setIsAsking(true)} />
      <Suspense fallback={null}>{isAsking ? <NewTaskSheet creatable={creatable} org={answer.org} teamName={label} onClose={() => setIsAsking(false)} /> : null}</Suspense>
    </>
  )
}
