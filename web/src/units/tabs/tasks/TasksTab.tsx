import { useSuspenseQuery } from '@tanstack/react-query'
import type { OrgChart } from '../../../api/clientApi'
import { useApi } from '../../../api/context'
import { ticketsQuery } from '../../../api/lazyQueries/tickets'
import { useI18n } from '../../../i18n'
import { Region } from '../../../shared/Region'
import { Loading, Skeleton } from '../../../shared/Skeleton'
import type { OpeningTask } from '..'
import { TasksView } from './TasksView'
import '../../../i18n/areas/unitTasks'

/** What a tab of a unit's page is given (`units/tabs/index.ts`): the org, its chart (already read) and the unit whose page it is. */
export interface TasksTabProps {
  org: string
  chart: OrgChart
  unit: string
  assignee?: string | undefined
  onAssignee?: ((assignee: string | undefined) => void) | undefined
  opening?: OpeningTask | undefined
}

/**
 * The shape of the tab while its answer is read: the words the tab always has stay, and only the values that come from the node are bars (the counts on the switch, and
 * the rows).
 */
function TasksSkeleton() {
  const { t } = useI18n()
  return (
    <Loading>
      <div className="period ut-switch" aria-hidden="true">
        <span className="btn primary">{t.unitTasks.tasks('')}<Skeleton kind="short" /></span>
        <span className="btn">{t.unitTasks.projects('')}<Skeleton kind="short" /></span>
      </div>
      {[0, 1, 2, 3, 4].map((row) => (
        <div key={row} className="ut-skeleton-row"><Skeleton /></div>
      ))}
      <span className="sr-only">{t.unitTasks.loading}</span>
    </Loading>
  )
}

function TasksOfOrg({ org, chart, unit, assignee, onAssignee, opening }: TasksTabProps) {
  const api = useApi()
  const { data } = useSuspenseQuery(ticketsQuery(api, org))
  return <TasksView chart={chart} unit={unit} answer={data} assignee={assignee} onAssignee={onAssignee} opening={opening} />
}

/**
 * The タスク tab of a unit's page: the unit's tasks and projects, read from the owner's tickets of the org. Whether the viewer has the tab is the page's to decide
 * (`useTasksAccess`), so a read that fails here, for any reason, is the region's failure, with its retry.
 */
export default function TasksTab({ org, chart, unit, assignee, onAssignee, opening }: TasksTabProps) {
  const { t } = useI18n()
  return (
    <Region what={t.unitTasks.what} skeleton={<TasksSkeleton />}>
      <TasksOfOrg org={org} chart={chart} unit={unit} assignee={assignee} onAssignee={onAssignee} opening={opening} />
    </Region>
  )
}
