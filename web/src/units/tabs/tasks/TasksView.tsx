import { useMemo, useState } from 'react'
import type { OrgChart } from '../../../api/clientApi'
import type { OrgTicketsAnswer } from '../../../api/ticketsAnswers'
import { useI18n } from '../../../i18n'
import { useOutbox } from '../../../outbox/OutboxProvider'
import { NEW_TICKET_PRIORITIES } from '../../../tickets/createTicket'
import { treeOf } from '../../unitModel'
import { answerOfUnit, tasksOfUnit, teamsOfUnit } from '../../unitTasks'
import { ProjectDetail } from './ProjectDetail'
import { ProjectList } from './ProjectList'
import { TaskBoard } from './TaskBoard'
import { TaskDetail } from './TaskDetail'
import { TaskFilters } from './TaskFilters'
import { TaskList } from './TaskList'
import { assigneesOf, hasFilters, itemsOf, NO_FILTERS, openCount, projectsMatching, shortTitle, tasksMatching, type Filters, type Task } from './taskModel'
import '../../../theme/flat.css'
import './tasks.css'
import '../../../i18n/areas/unitTasks'

/** A detail that is open: a task or a project, by the key the tab knows it by. */
type Opened = { kind: 'task' | 'project'; key: string }

interface ViewProps {
  chart: OrgChart
  unit: string
  /** The owner's tickets of the org, as the node answered (`GET /api/orgs/<org>/tickets`). */
  answer: OrgTicketsAnswer
  /** The assignee the address narrows the tasks to (`?assignee=`: a runtime name, or `none` for a task nobody holds); nothing for all. Kept in the address when `onAssignee` is given. */
  assignee?: string | undefined
  onAssignee?: ((assignee: string | undefined) => void) | undefined
}

/**
 * The tasks and the projects of a unit: the tickets of every team that runs in it or under it, merged, as a list by state or as the projects with how far
 * each is. The tab reads nothing of its own beyond the answer it is given, draws no number that answer did not hold, and names a team that did not
 * answer instead of counting it as none.
 */
export function TasksView({ chart, unit, answer, assignee, onAssignee }: ViewProps) {
  const { t, fmt } = useI18n()
  const [view, setView] = useState<'tasks' | 'projects'>('tasks')
  // The priority and the project are the screen's own; the assignee is the address's where it is given, so that a link can open the tab narrowed to one person.
  const [chosen, setChosen] = useState<Filters>(NO_FILTERS)
  const filters = useMemo((): Filters => (onAssignee === undefined ? chosen : { ...chosen, assignee: assignee ?? 'all' }), [chosen, assignee, onAssignee])
  const setFilters = (next: Filters): void => {
    setChosen(next)
    if (onAssignee !== undefined && next.assignee !== filters.assignee) onAssignee(next.assignee === 'all' ? undefined : next.assignee)
  }
  const [layout, setLayout] = useState<'list' | 'board'>('list')
  const [showDone, setShowDone] = useState(false)
  const [selected, setSelected] = useState<string | undefined>(undefined)
  // What is open over the list or the board, the way back kept: a task opened from a project goes back to the project.
  // stand-in-ok(device): what the owner has opened on this screen, not a value of the node's.
  const [trail, setTrail] = useState<readonly Opened[]>([])
  const scoped = useMemo(() => {
    const unitTasks = tasksOfUnit(answer, teamsOfUnit(treeOf(chart), unit))
    return { unitTasks, ...itemsOf(answerOfUnit(answer, unitTasks).teams) }
  }, [answer, chart, unit])
  const { unitTasks, tasks, projects } = scoped
  const label = (team: string): string => chart.units.find((one) => one.id === team)?.label ?? team
  // The team a task comes from is named only where tasks come from more than one team: in a unit of one team it would say the same on every row.
  const teamName = unitTasks.teams.length > 1 ? label : undefined
  // The tickets this browser has asked for and the node has not taken: drawn at once in the backlog, with a reference of their own, until the node's answer has the real one.
  const kept = useOutbox().entries
  const provisional = useMemo(
    () =>
      kept.flatMap((entry): Task[] => {
        if (entry.kind !== 'ticket' || entry.org !== answer.org || !unitTasks.teams.some((one) => one.team === entry.team)) return []
        const project = projects.find((one) => one.team === entry.team && one.epic.createWith === entry.envelope.body.target)
        const priority = NEW_TICKET_PRIORITIES.find((one) => one === entry.draft.choice)
        return [
          {
            key: `new:${entry.id}`,
            team: entry.team,
            isProvisional: true,
            ticket: { ref: t.unitTasks.newTask.provisionalRef(entry.id.slice(0, 6)), title: entry.itemTitle, status: 'backlog', pullRequests: [], ...(priority === undefined ? {} : { effectivePriority: priority }) },
            ...(project === undefined ? {} : { project: { key: project.key, title: shortTitle(project.epic.title) } }),
          },
        ]
      }),
    [kept, answer.org, unitTasks.teams, projects, t],
  )
  const shownTasks = useMemo(() => tasksMatching([...tasks, ...provisional], filters), [tasks, provisional, filters])
  const shownProjects = useMemo(() => projectsMatching(projects, filters), [projects, filters])
  const missing = unitTasks.unavailable
  // The assignee a link names is a choice even when none of the tasks has them (a person who holds nothing here): the list then says nothing matches, and the way out.
  const assigneeChoices = useMemo(() => {
    const names = assigneesOf(view === 'tasks' ? tasks.map(({ ticket }) => ticket) : projects.map(({ epic }) => epic))
    return filters.assignee === 'all' || filters.assignee === 'none' || names.includes(filters.assignee) ? names : [...names, filters.assignee]
  }, [view, tasks, projects, filters.assignee])
  const opened = trail.at(-1)
  const open = (item: Opened, from: 'list' | 'detail'): void => {
    setSelected(item.key)
    setTrail((was) => (from === 'detail' ? [...was, item] : [item]))
  }
  const back = (): void => setTrail((was) => was.slice(0, -1))
  const isEmpty = tasks.length === 0 && projects.length === 0
  const shown = view === 'tasks' ? shownTasks.length : shownProjects.length
  const taskOpened = opened?.kind === 'task' ? tasks.find((one) => one.key === opened.key) : undefined
  const projectOpened = opened?.kind === 'project' ? projects.find((one) => one.key === opened.key) : undefined
  // The way back is named for where it goes: the tab, the project a task was opened from, or the task a project was opened from.
  const previous = trail.at(-2)
  const previousTask = previous?.kind === 'task' ? tasks.find((one) => one.key === previous.key) : undefined
  const backTo = previous?.kind === 'project' ? t.unitTasks.detail.project : previousTask === undefined ? t.unitTasks.detail.back : previousTask.ticket.ref
  return (
    <div className="ut">
      <div hidden={taskOpened !== undefined || projectOpened !== undefined}>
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
            <div className="ut-tools">
              <TaskFilters
                filters={filters}
                onChange={setFilters}
                assignees={assigneeChoices}
                projects={projects.map(({ key, epic }) => ({ key, title: epic.title }))}
                view={view}
              />
              <div className="ut-tools-end">
              {view === 'tasks' ? (
                <div className="ut-layout">
                  <div className="ut-segment" role="group" aria-label={t.unitTasks.view.label}>
                    <button type="button" aria-pressed={layout === 'list'} onClick={() => setLayout('list')}>{t.unitTasks.view.list}</button>
                    <button type="button" aria-pressed={layout === 'board'} onClick={() => setLayout('board')}>{t.unitTasks.view.board}</button>
                  </div>
                  {layout === 'board' ? (
                    <label className="ut-check">
                      <input type="checkbox" checked={showDone} onChange={(event) => setShowDone(event.target.checked)} />
                      <span>{t.unitTasks.showDone}</span>
                    </label>
                  ) : null}
                </div>
              ) : null}
              </div>
            </div>
            {shown === 0 && hasFilters(filters) ? (
              <div className="empty">
                <p className="muted">{t.unitTasks.noMatch.text}</p>
                <button type="button" className="btn small" onClick={() => setFilters(NO_FILTERS)}>
                  {t.unitTasks.noMatch.remove}
                </button>
              </div>
            ) : view === 'tasks' ? (
              layout === 'board' ? (
                <TaskBoard tasks={shownTasks} showDone={showDone} teamName={teamName} selected={selected} onOpen={(key) => open({ kind: 'task', key }, 'list')} />
              ) : (
                <TaskList tasks={shownTasks} teamName={teamName} selected={selected} onSelect={(key) => open({ kind: 'task', key }, 'list')} />
              )
            ) : (
              <ProjectList projects={shownProjects} teamName={teamName} selected={selected} onSelect={(key) => open({ kind: 'project', key }, 'list')} />
            )}
          </>
        )}
      </div>
      {taskOpened === undefined ? null : (
        <TaskDetail
          org={answer.org}
          task={taskOpened}
          project={taskOpened.project === undefined ? undefined : projects.find((one) => one.key === taskOpened.project?.key)}
          teamName={label(taskOpened.team)}
          backTo={backTo}
          onOpenProject={(key) => open({ kind: 'project', key }, 'detail')}
          onClose={back}
        />
      )}
      {projectOpened === undefined ? null : (
        <ProjectDetail
          org={answer.org}
          project={projectOpened}
          tasks={tasks}
          teamName={label(projectOpened.team)}
          teamNameOf={teamName}
          selected={selected}
          backTo={backTo}
          onOpenTask={(key) => open({ kind: 'task', key }, 'detail')}
          onClose={back}
        />
      )}
    </div>
  )
}
