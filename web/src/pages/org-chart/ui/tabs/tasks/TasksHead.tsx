import { useEffect, type ReactNode } from 'react'
import type { ShownStatus } from '@/api/ticketsAnswers'
import { LoadFailed, useOnDemand, whenIdle } from '@/shared/lib/loading'
import { tools } from './parts'
import { AssigneeChip, ToolsShape } from './shapes'
import { NO_FILTERS, type Filters, type TaskView } from './taskModel'
import type { StateChoice } from './treeModel'
import type { ViewChoices } from './periodModel'

interface HeadProps {
  choices: ViewChoices
  view: TaskView
  onView: (view: TaskView) => void
  filters: Filters
  onFilters: (filters: Filters) => void
  assignees: readonly string[]
  projects: readonly { key: string; title: string }[]
  showDone: boolean
  onShowDone: (showDone: boolean) => void
  /** The tree's own narrowing by state; none where the tree is not shown. */
  stateRow: { states: readonly ShownStatus[]; chosen: StateChoice; onChoose: (chosen: StateChoice) => void } | undefined
  add: ReactNode
}

/**
 * What stands over the tasks: the row of views with the button that asks for a task at its end, and under it the filters with what the view has of its own (the
 * tree its states, the board its finished column). The list does not wait for it: its files are asked for once the list is painted, and its shape holds its
 * place until then.
 */
export function TasksHead({ choices, view, onView, filters, onFilters, assignees, projects, showDone, onShowDone, stateRow, add }: HeadProps) {
  const { part, failures, ask } = useOnDemand(tools)
  const isHeld = part === undefined && failures === 0
  useEffect(() => (isHeld ? whenIdle(ask) : undefined), [isHeld, ask])
  if (part === undefined) {
    if (failures === 0) return <ToolsShape choices={choices} view={view} states={stateRow?.states} filters={filters} add={add} />
    // The row did not come. What an address narrows the list to stays written, so that it is not taken for all of it, and the one button that asks for a task stays.
    return (
      <>
        <LoadFailed isPart failures={failures} onTryAgain={ask} waiting={<ToolsShape choices={choices} view={view} states={stateRow?.states} filters={NO_FILTERS} add={null} />} />
        <div className="ut-tools">
          <AssigneeChip assignee={filters.assignee} />
          {add}
        </div>
      </>
    )
  }
  return (
    <>
      <div className="ut-top">
        <part.ViewSwitch choices={choices} view={view} onView={onView} />
        {add}
      </div>
      <div className="ut-tools">
        <part.TaskFilters filters={filters} onChange={onFilters} assignees={assignees} projects={projects} view={view === 'projects' ? 'projects' : 'tasks'} />
        {view === 'board' ? <part.ShowDone showDone={showDone} onShowDone={onShowDone} /> : null}
        {stateRow === undefined ? null : <part.StateChoices states={stateRow.states} chosen={stateRow.chosen} onChoose={stateRow.onChoose} />}
      </div>
    </>
  )
}
