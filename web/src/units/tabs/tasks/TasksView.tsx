import { useMemo, useState } from 'react'
import type { OrgChart } from '../../../api/clientApi'
import type { OrgTicketsAnswer } from '../../../api/ticketsAnswers'
import { useI18n } from '../../../i18n'
import { treeOf } from '../../unitModel'
import { answerOfUnit, tasksOfUnit, teamsOfUnit } from '../../unitTasks'
import { ProjectList } from './ProjectList'
import { TaskFilters } from './TaskFilters'
import { TaskList } from './TaskList'
import { assigneesOf, hasFilters, itemsOf, NO_FILTERS, openCount, projectsMatching, tasksMatching, type Filters } from './taskModel'
import '../../../theme/flat.css'
import './tasks.css'
import '../../../i18n/areas/unitTasks'

interface ViewProps {
  chart: OrgChart
  unit: string
  /** The owner's tickets of the org, as the node answered (`GET /api/orgs/<org>/tickets`). */
  answer: OrgTicketsAnswer
}

/**
 * The tasks and the projects of a unit: the tickets of every team that runs in it or under it, merged, as a list by state or as the projects with how far
 * each is. The tab reads nothing of its own beyond the answer it is given, draws no number that answer did not hold, and names a team that did not
 * answer instead of counting it as none.
 */
export function TasksView({ chart, unit, answer }: ViewProps) {
  const { t, fmt } = useI18n()
  const [view, setView] = useState<'tasks' | 'projects'>('tasks')
  const [filters, setFilters] = useState<Filters>(NO_FILTERS)
  const [selected, setSelected] = useState<string | undefined>(undefined)
  const scoped = useMemo(() => {
    const unitTasks = tasksOfUnit(answer, teamsOfUnit(treeOf(chart), unit))
    return { unitTasks, ...itemsOf(answerOfUnit(answer, unitTasks).teams) }
  }, [answer, chart, unit])
  const { unitTasks, tasks, projects } = scoped
  const label = (team: string): string => chart.units.find((one) => one.id === team)?.label ?? team
  // The team a task comes from is named only where tasks come from more than one team: in a unit of one team it would say the same on every row.
  const teamName = unitTasks.teams.length > 1 ? label : undefined
  const shownTasks = useMemo(() => tasksMatching(tasks, filters), [tasks, filters])
  const shownProjects = useMemo(() => projectsMatching(projects, filters), [projects, filters])
  const missing = unitTasks.unavailable
  const isEmpty = tasks.length === 0 && projects.length === 0
  const shown = view === 'tasks' ? shownTasks.length : shownProjects.length
  return (
    <div className="ut">
      {missing.length === 0 ? null : (
        <div className="ut-missing" role="status">
          <p>{t.unitTasks.teamsMissing}</p>
          <ul>
            {missing.map((one) => (
              <li key={one.team}>{t.unitTasks.missing(label(one.team), one.reason ?? t.unitTasks.notNamed)}</li>
            ))}
          </ul>
        </div>
      )}
      {!unitTasks.hasTeam ? (
        <div className="empty">
          <strong>{t.unitTasks.noTeam.title}</strong>
          <p className="muted">{t.unitTasks.noTeam.text}</p>
        </div>
      ) : isEmpty ? (
        missing.length > 0 ? null : (
          <div className="empty">
            <strong>{t.unitTasks.empty.title}</strong>
            <p className="muted">{t.unitTasks.empty.text}</p>
          </div>
        )
      ) : (
        <>
          <div className="period ut-switch" role="group" aria-label={t.unitTasks.switchLabel}>
            <button type="button" className={view === 'tasks' ? 'btn primary' : 'btn'} aria-pressed={view === 'tasks'} onClick={() => setView('tasks')}>
              {t.unitTasks.tasks(fmt.integer(openCount(tasks)))}
            </button>
            <button type="button" className={view === 'projects' ? 'btn primary' : 'btn'} aria-pressed={view === 'projects'} onClick={() => setView('projects')}>
              {t.unitTasks.projects(fmt.integer(projects.length))}
            </button>
          </div>
          <TaskFilters
            filters={filters}
            onChange={setFilters}
            assignees={assigneesOf(view === 'tasks' ? tasks.map(({ ticket }) => ticket) : projects.map(({ epic }) => epic))}
            projects={projects.map(({ key, epic }) => ({ key, title: epic.title }))}
            view={view}
          />
          {shown === 0 && hasFilters(filters) ? (
            <div className="empty">
              <p className="muted">{t.unitTasks.noMatch.text}</p>
              <button type="button" className="btn small" onClick={() => setFilters(NO_FILTERS)}>
                {t.unitTasks.noMatch.remove}
              </button>
            </div>
          ) : view === 'tasks' ? (
            <TaskList tasks={shownTasks} teamName={teamName} selected={selected} onSelect={setSelected} />
          ) : (
            <ProjectList projects={shownProjects} teamName={teamName} selected={selected} onSelect={setSelected} />
          )}
        </>
      )}
    </div>
  )
}
