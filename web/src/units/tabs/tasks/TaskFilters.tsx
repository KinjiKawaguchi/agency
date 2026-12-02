import { useI18n } from '../../../i18n'
import { priorityWord } from './icons'
import { hasFilters, PRIORITY_FILTERS, type Filters, type PriorityFilter } from './taskModel'
import '../../../i18n/areas/unitTasks'

interface FilterProps {
  filters: Filters
  onChange: (next: Filters) => void
  assignees: readonly string[]
  projects: ReadonlyArray<{ key: string; title: string }>
  /** Only the tasks' list narrows by a project in no project; the projects' list names the project itself. */
  view: 'tasks' | 'projects'
}

/** The filters of the tab: a priority, an assignee and a project, each a labelled choice that starts at "All". */
export function TaskFilters({ filters, onChange, assignees, projects, view }: FilterProps) {
  const { t } = useI18n()
  const words = t.unitTasks.filters
  return (
    <div className="ut-filters" role="group" aria-label={words.label}>
      <label>
        <span>{words.priority}</span>
        <select value={filters.priority} onChange={(event) => onChange({ ...filters, priority: event.target.value as PriorityFilter })}>
          {PRIORITY_FILTERS.map((one) => (
            <option key={one} value={one}>{one === 'all' ? words.all : t.unitTasks.priorities[priorityWord(one === 'none' ? undefined : one)]}</option>
          ))}
        </select>
      </label>
      <label>
        <span>{words.assignee}</span>
        <select value={filters.assignee} onChange={(event) => onChange({ ...filters, assignee: event.target.value })}>
          <option value="all">{words.all}</option>
          <option value="none">{words.unassigned}</option>
          {assignees.map((name) => (
            <option key={name} value={name}>{name}</option>
          ))}
        </select>
      </label>
      <label>
        <span>{words.project}</span>
        <select value={filters.project} onChange={(event) => onChange({ ...filters, project: event.target.value })}>
          <option value="all">{words.all}</option>
          {view === 'projects' ? null : <option value="none">{words.noProject}</option>}
          {projects.map((project) => (
            <option key={project.key} value={project.key}>{project.title}</option>
          ))}
        </select>
      </label>
      {hasFilters(filters) ? (
        <button type="button" className="btn small" onClick={() => onChange({ priority: 'all', assignee: 'all', project: 'all' })}>
          {words.remove}
        </button>
      ) : null}
    </div>
  )
}
