import { useI18n } from '@/i18n'
import { Icon } from '@/icons/Icon'
import { Checkbox } from '@/shared/ui/checkbox'
import { ToggleGroup, ToggleGroupItem } from '@/shared/ui/toggle-group'
import '@/shared/ui/theme.css'
import '@/i18n/areas/unitTasks'

export type TasksOrProjects = 'tasks' | 'projects'
export type TaskLayout = 'list' | 'board'

/** Tasks or projects, each with its icon and how many there are of it. */
export function TasksOrProjectsSwitch({ view, onView, tasks, projects }: { view: TasksOrProjects; onView: (view: TasksOrProjects) => void; tasks: string; projects: string }) {
  const { t } = useI18n()
  return (
    <ToggleGroup
      className="ut-switch"
      aria-label={t.unitTasks.switchLabel}
      value={[view]}
      onValueChange={([next]) => {
        // A press on the one that is on would leave none: it stays on.
        if (next !== undefined) onView(next as TasksOrProjects)
      }}
    >
      <ToggleGroupItem value="tasks">
        <Icon name="tasks" />
        {tasks}
      </ToggleGroupItem>
      <ToggleGroupItem value="projects">
        <Icon name="target" />
        {projects}
      </ToggleGroupItem>
    </ToggleGroup>
  )
}

interface LayoutProps {
  layout: TaskLayout
  onLayout: (layout: TaskLayout) => void
  showDone: boolean
  onShowDone: (showDone: boolean) => void
}

/** How the tasks are laid out, and on the board whether the finished ones have their column. */
export function LayoutSwitch({ layout, onLayout, showDone, onShowDone }: LayoutProps) {
  const { t } = useI18n()
  return (
    <div className="ut-layout">
      <ToggleGroup
        aria-label={t.unitTasks.view.label}
        variant="outline"
        size="sm"
        value={[layout]}
        onValueChange={([next]) => {
          if (next !== undefined) onLayout(next as TaskLayout)
        }}
      >
        <ToggleGroupItem value="list">{t.unitTasks.view.list}</ToggleGroupItem>
        <ToggleGroupItem value="board">{t.unitTasks.view.board}</ToggleGroupItem>
      </ToggleGroup>
      {layout === 'board' ? (
        <label className="ut-check">
          <Checkbox checked={showDone} onChange={(event) => onShowDone(event.target.checked)} />
          <span>{t.unitTasks.showDone}</span>
        </label>
      ) : null}
    </div>
  )
}
