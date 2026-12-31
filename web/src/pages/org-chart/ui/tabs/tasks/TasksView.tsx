import { useCallback, useLayoutEffect, useMemo, useRef, useState } from 'react'
import type { OrgChart } from '@/api/clientApi'
import type { OrgTicketsAnswer } from '@/api/ticketsAnswers'
import { useI18n } from '@/i18n'
import { Icon } from '@/icons/Icon'
import type { Messages } from '@/i18n/en'
import { knownReasonCode } from '@/shared/reasonCode'
import { OnDemandPart } from '@/shared/lib/loading'
import { PlainButton } from '@/shared/ui/plain-button'
import type { OpeningTask } from '..'
import { Side } from '../../side/Side'
import type { WaysOut } from './DetailShell'
import { NEW_TICKET_PRIORITIES } from './createTicket'
import { teamsOfUnit, treeOf } from '../../../model/unitModel'
import { answerOfUnit, tasksOfUnit, type MissingTeam } from '../../../model/unitTasks'
import { AddTask, AddTaskSheet, useCreatable } from './AddTask'
import { projectDetail, projectsProgress, taskBoard, taskDetail, taskPeriods } from './parts'
import { choicesOf, periodsOf } from './periodModel'
import { DETAIL_SHAPE, DetailWaiting, RowsShape } from './shapes'
import { TaskList } from './TaskList'
import { TasksHead } from './TasksHead'
import { TaskBranches, TaskTree } from './TaskTree'
import { rootsOf, statesOf, tasksInState, type StateChoice } from './treeModel'
import { useAskedTasks } from './useAskedTasks'
import { assigneesOf, hasFilters, NO_FILTERS, projectRows, projectsMatching, tasksMatching, type Filters, type TaskView } from './taskModel'
import { itemsOf, shortTitle, taskKeyOf, type Task } from '@/entities/task'
import '@/shared/ui/theme.css'
import '@/theme/flat.css'
import './tasks.css'
import type { DeskItem } from '@/entities/request'
import '@/i18n/areas/unitTasks'

/** A detail that is open: a task or a project, by the key the tab knows it by. */
type Opened = { kind: 'task' | 'project'; key: string }

interface ViewProps {
  requests?: readonly DeskItem[]
  chart: OrgChart
  unit: string
  /** The owner's tickets of the org, as the node answered (`GET /api/orgs/<org>/tickets`). */
  answer: OrgTicketsAnswer
  /** The assignee the address narrows the tasks to (`?assignee=`: a runtime name, or `none` for a task nobody holds); nothing for all. Kept in the address when `onAssignee` is given. */
  assignee?: string | undefined
  onAssignee?: ((assignee: string | undefined) => void) | undefined
  /** A task to have open from the start, and the page that asked for it: the way back from that task leads there, named for it. */
  opening?: OpeningTask | undefined
}

/**
 * The tasks and the projects of a unit: the tickets of every team that runs in it or under it, merged, as a list by state or as the projects with how far
 * each is. The tab reads nothing of its own beyond the answer it is given, draws no number that answer did not hold, and names a team that did not
 * answer instead of counting it as none.
 */
/** The line of a team whose tasks are not here: the code's sentence when the node gave a code this client knows, and never the node's own text. */
function missingLine(t: Messages, one: MissingTeam, name: string): string {
  if (one.reason === undefined) return t.unitTasks.notNamed(name)
  const code = knownReasonCode(one.code)
  return code === undefined ? t.unitTasks.missing(name) : t.unitTasks.missingFor(name, t.app.reasonCodes[code])
}

export function TasksView({ requests, chart, unit, answer, assignee, onAssignee, opening }: ViewProps) {
  const { t, locale } = useI18n()
  const [requested, setView] = useState<TaskView>('tree')
  // The priority and the project are the screen's own; the assignee is the address's where it is given, so that a link can open the tab narrowed to one person.
  const [chosen, setChosen] = useState<Filters>(NO_FILTERS)
  const filters = useMemo((): Filters => (onAssignee === undefined ? chosen : { ...chosen, assignee: assignee ?? 'all' }), [chosen, assignee, onAssignee])
  const setFilters = (next: Filters): void => {
    setChosen(next)
    if (onAssignee !== undefined && next.assignee !== filters.assignee) onAssignee(next.assignee === 'all' ? undefined : next.assignee)
  }
  const [showDone, setShowDone] = useState(false)
  // Every tree shares this filter. The list and board group by state themselves.
  const [stateChoice, setStateChoice] = useState<StateChoice>('all')
  const scoped = useMemo(() => {
    const unitTasks = tasksOfUnit(answer, teamsOfUnit(treeOf(chart), unit))
    return { unitTasks, ...itemsOf(answerOfUnit(answer, unitTasks).teams, 'merged') }
  }, [answer, chart, unit])
  const { unitTasks, tasks, projects } = scoped
  const choices = choicesOf(unitTasks.teams)
  const view = choices.views.includes(requested) ? requested : 'tree'
  // An address names a task by the team it asks for, which may be any team that lists it: the row is the one the tab draws for it.
  const openingKey = opening === undefined ? undefined : taskKeyOf(tasks, opening.task)
  const [selected, setSelected] = useState<string | undefined>(openingKey)
  // What is open beside the list or the board, the way back kept: a task opened from a project goes back to the project.
  const [trail, setTrail] = useState<readonly Opened[]>(openingKey === undefined ? [] : [{ kind: 'task', key: openingKey }])
  // The next unit's page opens with nothing beside it.
  const [unitShown, setUnitShown] = useState(unit)
  if (unitShown !== unit) {
    setUnitShown(unit)
    setTrail([])
  }
  const list = useRef<HTMLDivElement>(null)
  const opener = useRef<HTMLElement>(null)
  const close = useCallback(() => setTrail([]), [])
  const label = (team: string): string => chart.units.find((one) => one.id === team)?.label ?? team
  // The detail names every team that lists an item; a row names the last of them in the unit's order, the one nearest the item (a team under the
  // unit reads a part of the board that the unit's own team may read whole), so that the tag leaves the title its room.
  const names = (teams: readonly string[]): string => new Intl.ListFormat(locale === 'en' ? 'en-GB' : 'ja').format(teams.map(label))
  const nearest = (teams: readonly string[]): string => teams.slice(-1).map(label).join('')
  // The team a task comes from is named only where tasks come from more than one team: in a unit of one team it would say the same on every row.
  const teamName = unitTasks.teams.length > 1 ? nearest : undefined
  // The tasks the owner asked for that the tickets answer does not hold yet: drawn in the backlog with a reference of their own, until the answer has the real one.
  const asked = useAskedTasks(answer.org)
  const provisional = useMemo(
    () =>
      asked.flatMap((one): Task[] => {
        if (!unitTasks.teams.some((team) => team.team === one.team)) return []
        const project = projects.find((found) => found.listings.some(({ team, epic }) => team === one.team && epic.createWith === one.place))
        const priority = NEW_TICKET_PRIORITIES.find((choice) => choice === one.choice)
        return [
          {
            key: `new:${one.id}`,
            team: one.team,
            teams: [one.team],
            isProvisional: true,
            ticket: { ref: t.unitTasks.newTask.provisionalRef(one.id.slice(0, 6)), title: one.title, status: 'backlog', pullRequests: [], ...(priority === undefined ? {} : { effectivePriority: priority }) },
            ...(project === undefined ? {} : { project: { key: project.key, title: shortTitle(project.epic.title) } }),
          },
        ]
      }),
    [asked, unitTasks.teams, projects, t],
  )
  const allTasks = useMemo(() => [...tasks, ...provisional], [tasks, provisional])
  // State choices, counts and rows must agree on which tasks the source can place.
  const periods = useMemo(() => view === 'milestones' || view === 'iterations' ? periodsOf(unitTasks.teams, view, allTasks) : undefined, [unitTasks.teams, view, allTasks])
  const eligible = useMemo(() => periods === undefined ? allTasks : periods.flatMap((group) => group.tasks), [periods, allTasks])
  const missingGrouping = useMemo(() => {
    if (periods === undefined) return []
    const groupedKeys = new Set(eligible.map((task) => task.key))
    return [...new Set(tasks.filter((task) => !groupedKeys.has(task.key)).flatMap((task) => task.teams))]
  }, [periods, eligible, tasks])
  const shownTasks = useMemo(() => tasksMatching(eligible, filters), [eligible, filters])
  // The projects the tab lists: a project whose tasks are all done is in no list.
  const listedProjects = useMemo(() => projectRows(projects), [projects])
  const shownProjects = useMemo(() => projectsMatching(listedProjects, filters), [listedProjects, filters])
  const missing = unitTasks.unavailable
  // The assignee a link names is a choice even when none of the tasks has them (a person who holds nothing here): the list then says nothing matches, and the way out.
  const assigneeChoices = useMemo(() => {
    const names = assigneesOf(view === 'projects' ? listedProjects.map(({ epic }) => epic) : tasks.map(({ ticket }) => ticket))
    return filters.assignee === 'all' || filters.assignee === 'none' || names.includes(filters.assignee) ? names : [...names, filters.assignee]
  }, [view, tasks, listedProjects, filters.assignee])
  const opened = trail.at(-1)
  const open = (item: Opened, from: 'list' | 'detail'): void => {
    if (from === 'list') opener.current = document.activeElement instanceof HTMLElement && document.activeElement !== document.body ? document.activeElement : null
    setSelected(item.key)
    setTrail((was) => (from === 'detail' ? [...was, item] : [item]))
  }
  // Safari gives a pressed button no keyboard, and an address presses none: the row that is marked then stands for it.
  useLayoutEffect(() => {
    if (opened !== undefined) opener.current ??= list.current?.querySelector<HTMLElement>("button[aria-current='true'], [aria-current='true'] button") ?? null
  }, [opened])
  // The first detail of a trail that was asked for by another page goes back to that page, and not to the list.
  const isAsked = opening !== undefined && trail.length === 1 && trail[0]?.key === openingKey
  const back = (): void => (isAsked ? opening.back.go() : setTrail((was) => was.slice(0, -1)))
  // A task that was just asked for is something to show, so that it appears where it was asked from.
  const isEmpty = tasks.length === 0 && provisional.length === 0 && listedProjects.length === 0
  const isTree = view === 'tree'
  const usesTree = isTree || periods !== undefined
  const treeTasks = useMemo(() => tasksInState(shownTasks, stateChoice), [shownTasks, stateChoice])
  const roots = useMemo(() => rootsOf(projects, treeTasks, allTasks), [projects, treeTasks, allTasks])
  const projectBranches = useMemo(() => new Map(
    (view === 'projects' ? rootsOf(shownProjects, shownTasks, allTasks) : []).flatMap((root) =>
      root.kind === 'project' ? [[root.key, root.branches] as const] : [],
    ),
  ), [view, shownProjects, shownTasks, allTasks])
  const shown = usesTree ? treeTasks.length : view === 'projects' ? shownProjects.length : shownTasks.length
  const isNarrowed = hasFilters(filters) || (usesTree && stateChoice !== 'all')
  const widen = (): void => {
    setFilters(NO_FILTERS)
    setStateChoice('all')
  }
  // The sheet is the view's and not its button's: the first task that arrives takes the button in the middle away, and what is typed in the sheet stays.
  const creatable = useCreatable(unitTasks.teams)
  const [isAsking, setIsAsking] = useState(false)
  const addTask = (isAlone: boolean) => (creatable.length === 0 ? null : <AddTask isAlone={isAlone} onAsk={() => setIsAsking(true)} />)
  // A team that did not answer may have tasks, so none is not said then.
  const noTasks =
    missing.length > 0 ? null : (
      <>
        <Icon name="tasks" />
        <strong>{t.unitTasks.noTasks}</strong>
      </>
    )
  const taskOpened = opened?.kind === 'task' ? tasks.find((one) => one.key === opened.key) : undefined
  const projectOpened = opened?.kind === 'project' ? projects.find((one) => one.key === opened.key) : undefined
  // The way back is named for where it goes: the page that asked for a task, the project a task was opened from, or the task a project was opened from. The list is beside what is open, so nothing leads back to it.
  const previous = trail.at(-2)
  const previousTask = previous?.kind === 'task' ? tasks.find((one) => one.key === previous.key) : undefined
  const backTo = isAsked ? opening.back.label : previous?.kind === 'project' ? t.unitTasks.detail.project : previousTask?.ticket.ref
  const ways: WaysOut = { back: backTo === undefined ? undefined : { label: backTo, go: back }, closeLabel: taskOpened === undefined ? t.unitTasks.detail.closeProject : t.unitTasks.detail.closeTask, onClose: close }
  const openTitle = taskOpened?.ticket.title ?? (projectOpened === undefined ? undefined : shortTitle(projectOpened.epic.title))
  return (
    <div className="ut">
      <div ref={list} className="ut-main">
        {missing.length === 0 ? null : (
          <div className="ut-missing" role="status">
            <p>{t.unitTasks.teamsMissing}</p>
            <ul>
              {missing.map((one) => (
                <li key={one.team}>{missingLine(t, one, label(one.team))}</li>
              ))}
            </ul>
          </div>
        )}
        {missingGrouping.length === 0 ? null : (
          <p className="ut-missing" role="status">{t.unitTasks.groupingUnavailable(names(missingGrouping))}</p>
        )}
        {!unitTasks.hasTeam ? (
          <div className="empty">
            <strong>{t.unitTasks.noTeam.title}</strong>
            <p className="muted">{t.unitTasks.noTeam.text}</p>
          </div>
        ) : isEmpty ? (
          // A task can still be asked of the teams that answered where another did not.
          <div className="empty ut-none">
            {noTasks}
            {addTask(true)}
          </div>
        ) : (
          <>
            <TasksHead
              choices={choices}
              view={view}
              onView={setView}
              filters={filters}
              onFilters={setFilters}
              assignees={assigneeChoices}
              projects={projects.map(({ key, epic }) => ({ key, title: epic.title }))}
              showDone={showDone}
              onShowDone={setShowDone}
              stateRow={usesTree ? { states: statesOf(eligible, stateChoice), chosen: stateChoice, onChoose: setStateChoice } : undefined}
              add={addTask(false)}
            />
            {shown === 0 && isNarrowed ? (
              <div className="empty">
                <p className="muted">{t.unitTasks.noMatch.text}</p>
                <PlainButton look="outline" onClick={widen}>
                  {t.unitTasks.noMatch.remove}
                </PlainButton>
              </div>
            ) : usesTree && shown === 0 ? missingGrouping.length > 0 ? null : (
              // Projects with no task yet make a tree with no row.
              <div className="empty ut-none">{noTasks}</div>
            ) : isTree ? (
              <TaskTree roots={roots} selected={selected} onOpenTask={(key) => open({ kind: 'task', key }, 'list')} onOpenProject={(key) => open({ kind: 'project', key }, 'list')} />
            ) : view === 'board' ? (
              <OnDemandPart key="board" source={taskBoard} shape={<RowsShape rows={3} />}>
                {({ TaskBoard }) => <TaskBoard tasks={shownTasks} showDone={showDone} teamName={teamName} selected={selected} onOpen={(key) => open({ kind: 'task', key }, 'list')} />}
              </OnDemandPart>
            ) : view === 'list' ? (
              <TaskList tasks={shownTasks} teamName={teamName} selected={selected} onSelect={(key) => open({ kind: 'task', key }, 'list')} />
            ) : periods !== undefined && (view === 'milestones' || view === 'iterations') ? (
              <OnDemandPart key={view} source={taskPeriods} shape={<RowsShape rows={3} />}>
                {({ TaskPeriods }) => (
                  <TaskPeriods
                    view={view}
                    tracker={choices.tracker}
                    periods={periods}
                    tasks={treeTasks}
                    all={allTasks}
                    projects={projects}
                    selected={selected}
                    onOpenTask={(key) => open({ kind: 'task', key }, 'list')}
                    onOpenProject={(key) => open({ kind: 'project', key }, 'list')}
                  />
                )}
              </OnDemandPart>
            ) : (
              <OnDemandPart key="projects" source={projectsProgress} shape={<RowsShape rows={shownProjects.length} />}>
                {({ ProjectsWithProgress }) => (
                  <ProjectsWithProgress
                    org={answer.org}
                    projects={shownProjects}
                    teams={unitTasks.teams.map((one) => one.team)}
                    teamName={teamName}
                    selected={selected}
                    onSelect={(key) => open({ kind: 'project', key }, 'list')}
                    childrenOf={(key) => {
                      const branches = projectBranches.get(key)
                      return branches === undefined ? null : (
                        <div className="ut-project-children">
                          <TaskBranches parent={key} branches={branches} selected={selected} onOpenTask={(task) => open({ kind: 'task', key: task }, 'list')} />
                        </div>
                      )
                    }}
                  />
                )}
              </OnDemandPart>
            )}
          </>
        )}
      </div>
      {isAsking && creatable.length > 0 ? <AddTaskSheet chart={chart} org={answer.org} creatable={creatable} onClose={() => setIsAsking(false)} /> : null}
      {openTitle === undefined ? null : (
        <Side label={openTitle} opener={opener} onClose={close}>
          {taskOpened === undefined ? null : (
            <OnDemandPart source={taskDetail} shape={DETAIL_SHAPE} around={(standing) => <DetailWaiting ways={ways}>{standing}</DetailWaiting>}>
              {({ TaskDetail }) => (
                <TaskDetail
                  org={answer.org}
                  task={taskOpened}
                  requests={requests}
                  project={taskOpened.project === undefined ? undefined : projects.find((one) => one.key === taskOpened.project?.key)}
                  teamName={names(taskOpened.teams)}
                  onOpenProject={(key) => open({ kind: 'project', key }, 'detail')}
                  ways={ways}
                />
              )}
            </OnDemandPart>
          )}
          {projectOpened === undefined ? null : (
            <OnDemandPart source={projectDetail} shape={DETAIL_SHAPE} around={(standing) => <DetailWaiting ways={ways}>{standing}</DetailWaiting>}>
              {({ ProjectDetail }) => (
                <ProjectDetail
                  org={answer.org}
                  chart={chart}
                  unit={unit}
                  project={projectOpened}
                  tasks={tasks}
                  teamName={names(projectOpened.teams)}
                  teamNameOf={teamName}
                  selected={selected}
                  onOpenTask={(key) => open({ kind: 'task', key }, 'detail')}
                  ways={ways}
                />
              )}
            </OnDemandPart>
          )}
        </Side>
      )}
    </div>
  )
}
