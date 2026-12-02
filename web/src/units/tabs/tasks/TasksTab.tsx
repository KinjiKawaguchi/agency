import { useSuspenseQuery } from '@tanstack/react-query'
import type { OrgChart } from '../../../api/clientApi'
import { useApi } from '../../../api/context'
import { ticketsQuery } from '../../../api/queries'
import { useI18n } from '../../../i18n'
import { Region } from '../../../shared/Region'
import { Loading, Skeleton } from '../../../shared/Skeleton'
import { useTicketsAccess } from '../../../tickets/useTicketsAccess'
import { TasksView } from './TasksView'
import '../../../i18n/areas/unitTasks'

/** What a tab of a unit's page is given (`units/tabs/index.ts`): the org, its chart (already read) and the unit whose page it is. */
export interface TasksTabProps {
  org: string
  chart: OrgChart
  unit: string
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

function TasksOfOrg({ org, chart, unit }: TasksTabProps) {
  const api = useApi()
  const { data } = useSuspenseQuery(ticketsQuery(api, org))
  return <TasksView chart={chart} unit={unit} answer={data} />
}

/**
 * The タスク tab of a unit's page: the unit's tasks and projects, read from the owner's tickets of the org. The read is the owner's alone, so the tab is gated as
 * the tasks screen is (`useTicketsAccess`): a guest, a node that does not list the capability `tickets`, and a viewer the node answers 403 or 404 get nothing
 * drawn and nothing said, and the node is not asked again. A read that fails for any other reason (a node that is down) is the region's failure, with its retry.
 */
export default function TasksTab({ org, chart, unit }: TasksTabProps) {
  const { t } = useI18n()
  const access = useTicketsAccess()
  if (access.status === 'loading') return <TasksSkeleton />
  if (access.status === 'none') return null
  if (access.status === 'available' && !access.orgs.includes(org)) return null
  return (
    <Region what={t.unitTasks.what} skeleton={<TasksSkeleton />}>
      <TasksOfOrg org={org} chart={chart} unit={unit} />
    </Region>
  )
}
