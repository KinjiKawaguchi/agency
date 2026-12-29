import type { ReactNode } from 'react'
import type { ShownStatus } from '@/api/ticketsAnswers'
import { useI18n } from '@/i18n'
import { Icon } from '@/icons/Icon'
import { Loading, Skeleton } from '@/shared/Skeleton'
import { StateIcon } from '@/entities/task'
import { DetailHead, type WaysOut } from './DetailShell'
import { TASK_VIEWS, type Filters, type TaskView } from './taskModel'
import { TaskViewWord } from './TaskViewWord'
import type { ViewChoices } from './periodModel'
import '@/i18n/areas/unitTasks'

// The shapes that stand where the parts of the tab will be, in their sizes, so that nothing moves when they come. A control's words are written in its
// shape: they are what gives it its width, and they are the client's own or the node's answer.

interface ToolsShapeProps {
  choices: ViewChoices
  view: TaskView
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

/** The row of views before it can be pressed: its words are the client's own, so they stand from the start. */
export const ViewsShape = ({ view, choices }: { view: TaskView; choices?: ViewChoices }) => (
  <div className="ut-views">
    {(choices?.views ?? TASK_VIEWS).map((one) => (
      <span key={one} data-on={one === view ? '' : undefined}>
        <TaskViewWord view={one} tracker={choices?.tracker} />
      </span>
    ))}
  </div>
)

export function ToolsShape({ choices, view, filters, states, add }: ToolsShapeProps) {
  const { t } = useI18n()
  return (
    <>
      <div className="ut-top">
        <ViewsShape view={view} choices={choices} />
        {add}
      </div>
      <div className="ut-tools">
        <div className="ut-filters">
          <span className="icon-button" aria-hidden="true"><Icon name="filter" /></span>
          {/* An address can narrow the tab to one person from the start: its chip has its place too. */}
          <AssigneeChip assignee={filters.assignee}>
            <Icon name="close" />
          </AssigneeChip>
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
      </div>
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
  <div className="ut-detail-body">
    <Loading>
      <Skeleton kind="title" />
      <Skeleton />
      <Skeleton />
      <Skeleton kind="short" />
    </Loading>
  </div>
)

/** A detail that is not here yet, with its ways out: the person is never held on a screen whose files did not come. */
export function DetailWaiting({ ways, children }: { ways: WaysOut; children: ReactNode }) {
  return (
    <div className="ut-detail">
      <DetailHead {...ways} />
      {children}
    </div>
  )
}
