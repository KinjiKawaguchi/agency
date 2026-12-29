import type { ReactNode } from 'react'
import type { ShownStatus } from '@/api/ticketsAnswers'
import { useI18n } from '@/i18n'
import { Icon } from '@/icons/Icon'
import { Loading, Skeleton } from '@/shared/Skeleton'
import { PlainButton } from '@/shared/ui/plain-button'
import { StateIcon } from '@/entities/task'
import type { Filters } from './taskModel'
import type { TasksOrProjects } from './TaskViews'
import '@/i18n/areas/unitTasks'

// The shapes that stand where the parts of the tab will be, in their sizes, so that nothing moves when they come. A control's words are written in its
// shape: they are what gives it its width, and they are the client's own or the node's answer.

interface ToolsShapeProps {
  view: TasksOrProjects
  tasks: string
  projects: string
  filters: Filters
  /** The states of the tree's own row; none where the tree is not shown. */
  states: readonly ShownStatus[] | undefined
  /** The button that asks for a task, which is there from the start. */
  add: ReactNode
}

/** Who the tab is narrowed to, as the filters' own chip says it, for where the filters are not there; `children` is what follows the words in the chip. */
export function AssigneeChip({ assignee, children }: { assignee: string; children?: ReactNode }) {
  const { t } = useI18n()
  const words = t.unitTasks.filters
  if (assignee === 'all') return null
  return (
    <div className="ut-fapplied">
      <span className="ut-achip ut-wait-chip">
        <span>{assignee === 'none' ? words.unassigned : words.assigneeOf(assignee)}</span>
        {children}
      </span>
    </div>
  )
}

export function ToolsShape({ view, tasks, projects, filters, states, add }: ToolsShapeProps) {
  const { t } = useI18n()
  return (
    <>
      <div className="ut-reading ut-switch">
        <span><Icon name="tasks" />{tasks}</span>
        <span><Icon name="target" />{projects}</span>
      </div>
      <div className="ut-tools">
        <div className="ut-filters">
          <span className="icon-button" aria-hidden="true"><Icon name="filter" /></span>
          {/* An address can narrow the tab to one person from the start: its chip has its place too. */}
          <AssigneeChip assignee={filters.assignee}>
            <Icon name="close" />
          </AssigneeChip>
        </div>
        {view === 'tasks' ? (
          <div className="ut-layout">
            <div className="ut-wait-group">
              <span>{t.unitTasks.view.tree}</span>
              <span>{t.unitTasks.view.list}</span>
              <span>{t.unitTasks.view.board}</span>
            </div>
          </div>
        ) : null}
        {add}
      </div>
      {states === undefined ? null : (
        <div className="ut-states ut-wait-group">
          <span>{t.unitTasks.allStates}</span>
          {states.map((state) => (
            <span key={state}>
              <StateIcon state={state} decorative />
              {t.unitTasks.states[state]}
            </span>
          ))}
        </div>
      )}
    </>
  )
}

/** A few rows of a list: the board's cards or the projects with their progress. */
export function RowsShape({ rows }: { rows: number }) {
  return (
    <Loading>
      {Array.from({ length: rows }, (_, row) => (
        <div key={row} className="ut-skeleton-row"><Skeleton /></div>
      ))}
    </Loading>
  )
}

export const DETAIL_SHAPE = (
  <Loading>
    <div className="ut-detail-grid">
      <div className="ut-detail-body">
        <Skeleton kind="title" />
        <Skeleton />
      </div>
      <div className="ut-detail-props">
        <Skeleton />
        <Skeleton />
      </div>
    </div>
  </Loading>
)

/** A detail that is not here yet, with its way back: the person is never held on a screen whose files did not come. */
export function DetailWaiting({ backTo, onClose, children }: { backTo: string; onClose: () => void; children: ReactNode }) {
  const { t } = useI18n()
  return (
    <div className="ut-detail">
      <PlainButton look="outline" className="ut-back" onClick={onClose}>
        {t.unitTasks.detail.backTo(backTo)}
      </PlainButton>
      {children}
    </div>
  )
}
