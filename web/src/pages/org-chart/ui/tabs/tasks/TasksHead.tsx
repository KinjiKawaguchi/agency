import { useEffect, type ReactNode } from 'react'
import type { ShownStatus } from '@/api/ticketsAnswers'
import { useI18n } from '@/i18n'
import { LoadFailed, useOnDemand, whenIdle } from '@/shared/lib/loading'
import { tools } from './parts'
import { AssigneeChip, ToolsShape } from './shapes'
import { NO_FILTERS, type Filters } from './taskModel'
import type { TaskLayout, TasksOrProjects } from './TaskViews'
import type { StateChoice } from './treeModel'
import '@/i18n/areas/unitTasks'

interface HeadProps {
  view: TasksOrProjects
  onView: (view: TasksOrProjects) => void
  openTasks: number
  listedProjects: number
  filters: Filters
  onFilters: (filters: Filters) => void
  assignees: readonly string[]
  projects: readonly { key: string; title: string }[]
  layout: TaskLayout
  onLayout: (layout: TaskLayout) => void
  showDone: boolean
  onShowDone: (showDone: boolean) => void
  /** The tree's own narrowing by state; none where the tree is not shown. */
  stateRow: { states: readonly ShownStatus[]; chosen: StateChoice; onChoose: (chosen: StateChoice) => void } | undefined
  add: ReactNode
}

/**
 * What stands over the list of the tasks or the projects: the choice between the two, the filters, the layout and the tree's states. The list does not wait for
 * it: its files are asked for once the list is painted, and its shape holds its place until then.
 */
export function TasksHead({ view, onView, openTasks, listedProjects, filters, onFilters, assignees, projects, layout, onLayout, showDone, onShowDone, stateRow, add }: HeadProps) {
  const { t, fmt } = useI18n()
  const { part, failures, ask } = useOnDemand(tools)
  const isHeld = part === undefined && failures === 0
  useEffect(() => (isHeld ? whenIdle(ask) : undefined), [isHeld, ask])
  const tasksWord = t.unitTasks.tasks(fmt.integer(openTasks))
  const projectsWord = t.unitTasks.projects(fmt.integer(listedProjects))
  if (part === undefined) {
    const words = { view, tasks: tasksWord, projects: projectsWord, states: stateRow?.states }
    if (failures === 0) return <ToolsShape {...words} filters={filters} add={add} />
    // The row did not come. What an address narrows the list to stays written, so that it is not taken for all of it, and the one button that asks for a task stays.
    return (
      <>
        <LoadFailed isPart failures={failures} onTryAgain={ask} waiting={<ToolsShape {...words} filters={NO_FILTERS} add={null} />} />
        <div className="ut-tools">
          <AssigneeChip assignee={filters.assignee} />
          {add}
        </div>
      </>
    )
  }
  return (
    <>
      <part.TasksOrProjectsSwitch view={view} onView={onView} tasks={tasksWord} projects={projectsWord} />
      <div className="ut-tools">
        <part.TaskFilters filters={filters} onChange={onFilters} assignees={assignees} projects={projects} view={view} />
        {view === 'tasks' ? <part.LayoutSwitch layout={layout} onLayout={onLayout} showDone={showDone} onShowDone={onShowDone} /> : null}
        {add}
      </div>
      {stateRow === undefined ? null : <part.StateChoices states={stateRow.states} chosen={stateRow.chosen} onChoose={stateRow.onChoose} />}
    </>
  )
}
