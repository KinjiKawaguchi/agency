// What the タスク tab of a unit shows and how it is cut: the tasks and the projects of the unit's teams (`../../unitTasks.ts`), as the nodes' answers
// have them. The node gave each ticket its state and its effective priority, and nothing here works out either; the tab only groups, filters and pages.
import type { OrgChart } from '../../../api/clientApi'
import type { ShownEpic, ShownPriority, ShownStatus, ShownTicket, TeamTickets } from '../../../api/ticketsAnswers'
import { progressOf } from './order'

/** The states a task is grouped by, in the order the tab lists them: what is being worked on first, what is finished last. */
export const STATE_ORDER: readonly ShownStatus[] = ['inProgress', 'release', 'next', 'backlog', 'done', 'unknown']

/** How many rows of a group show at once, and how many each "more" adds. */
export const PAGE = 50

/** A task: a ticket that is no project, with the teams that answered for it and the project it belongs to, if any. */
export interface Task {
  /** Unique in the tab: the first team that lists it and the reference (`keyOf`). */
  key: string
  /** The first team of the unit that lists it: the one whose answer the row draws. */
  team: string
  /** Every team of the unit that lists it, in the unit's order: more than one when teams read one board. */
  teams: readonly string[]
  ticket: ShownTicket
  project?: { key: string; title: string }
  /** A ticket the owner asked for that the node has not taken yet: drawn as it was asked for, with a reference that is not the board's, and not opened. */
  isProvisional?: boolean
}

/** A project: an epic, with the first team that lists it and what each team that lists it answered for it. */
export interface Project {
  key: string
  team: string
  teams: readonly string[]
  /** The epic as the first team answered it. */
  epic: ShownEpic
  /** The epic as each team that lists it answered it, in the unit's order: their places for a new ticket (`createWith`) are their own. */
  listings: ReadonlyArray<{ team: string; epic: ShownEpic }>
}

export const keyOf = (team: string, ref: string): string => `${team}/${ref}`

/** The node a team of the unit runs on (`ChartTeam.node`), or none when the chart does not say. */
export type NodeOf = (team: string) => string | undefined

/** Teams whose node is not known: no two of their references are taken as one item. */
export const NO_NODES: NodeOf = () => undefined

/** The node of each team of a chart, as its definition says (`units[].team.node`). */
export const nodeOfTeam =
  (chart: OrgChart): NodeOf =>
  (team) =>
    chart.units.find((one) => one.id === team)?.team?.node

/**
 * What makes two references one board item. A reference is the runtime's own string (`app#12`, a repository without its owner), so the same string from
 * teams on two nodes can name two items; teams on one node read that node's boards, where a string names one item. So two references are one item when
 * the strings are equal and their teams run on the same node, and a team whose node is not known shares its items with no other team.
 */
const itemOf = (team: string, ref: string, nodeOf: NodeOf): string => {
  const node = nodeOf(team)
  return node === undefined ? `team\u0000${team}\u0000${ref}` : `node\u0000${node}\u0000${ref}`
}

const refsOf = (team: TeamTickets): readonly string[] => [...team.epics.flatMap((epic) => [epic.ref, ...epic.children.map((child) => child.ref)]), ...team.withoutEpic.map((ticket) => ticket.ref)]

/** The key of each team's reference: that of the first team, in the given order, that lists the same item, so that every team's copy of an item has one key. */
export function keysOf(teams: readonly TeamTickets[], nodeOf: NodeOf): (team: string, ref: string) => string {
  const first = new Map<string, string>()
  for (const team of teams) {
    for (const ref of refsOf(team)) {
      const item = itemOf(team.team, ref, nodeOf)
      if (!first.has(item)) first.set(item, keyOf(team.team, ref))
    }
  }
  return (team, ref) => first.get(itemOf(team, ref, nodeOf)) ?? keyOf(team, ref)
}

const withTeam = (teams: readonly string[], team: string): readonly string[] => (teams.includes(team) ? teams : [...teams, team])

/**
 * The tasks of the teams (the children of each project, then the tickets in no project) and the projects, each once and in the order the nodes first gave
 * it: an item that several teams list (`keysOf`) is one row that names them all and draws the first team's answer.
 */
export function itemsOf(teams: readonly TeamTickets[], nodeOf: NodeOf = NO_NODES): { tasks: readonly Task[]; projects: readonly Project[] } {
  const keyFor = keysOf(teams, nodeOf)
  const tasks = new Map<string, Task>()
  const projects = new Map<string, Project>()
  const addTask = (team: string, ticket: ShownTicket, project?: Task['project']): void => {
    const key = keyFor(team, ticket.ref)
    const known = tasks.get(key)
    tasks.set(key, known === undefined ? { key, team, teams: [team], ticket, ...(project === undefined ? {} : { project }) } : { ...known, teams: withTeam(known.teams, team) })
  }
  for (const team of teams) {
    for (const epic of team.epics) {
      const key = keyFor(team.team, epic.ref)
      const known = projects.get(key)
      const listing = { team: team.team, epic }
      projects.set(key, known === undefined ? { key, team: team.team, teams: [team.team], epic, listings: [listing] } : { ...known, teams: withTeam(known.teams, team.team), listings: [...known.listings, listing] })
      const project = { key, title: shortTitle((known?.epic ?? epic).title) }
      for (const child of epic.children) addTask(team.team, child, project)
    }
    for (const ticket of team.withoutEpic) addTask(team.team, ticket)
  }
  return { tasks: [...tasks.values()], projects: [...projects.values()] }
}

/** The key of the task that `key` names: an address names a task by `keyOf` of the team it asks for, which may be any team that lists it; `key` itself when no task is it. */
export const taskKeyOf = (tasks: readonly Task[], key: string): string =>
  tasks.find((task) => task.key === key || task.teams.some((team) => keyOf(team, task.ticket.ref) === key))?.key ?? key

/** A title without the words a board puts in front of one: "Epic: " and a conventional commit's "feat(x): ". */
export const shortTitle = (title: string): string => title.replace(/^Epic:\s*/i, '').replace(/^[a-z]+(\([^)]*\))?!?:\s+/, '')

/** The priority a task is ordered by: 4 for the highest down to 1 for the low one; deferred, none and a word this page does not know are 0 or less. */
export function levelOf(priority: ShownPriority | undefined): number {
  switch (priority) {
    case 'highest':
      return 4
    case 'high':
      return 3
    case 'medium':
      return 2
    case 'low':
      return 1
    case 'deferred':
      return 0
    default:
      return -1
  }
}

export type PriorityFilter = 'all' | 'highest' | 'high' | 'medium' | 'low' | 'deferred' | 'none'
export const PRIORITY_FILTERS: readonly PriorityFilter[] = ['all', 'highest', 'high', 'medium', 'low', 'deferred', 'none']
/** The choices a row of chips offers for the priority: every one but "all", which is no choice. */
export const PRIORITY_CHOICES = PRIORITY_FILTERS.filter((one): one is Exclude<PriorityFilter, 'all'> => one !== 'all')

/** What the owner has narrowed the tab to: a priority, an assignee ('none' for a task nobody holds), a project ('none' for a task in no project). */
export interface Filters {
  priority: PriorityFilter
  assignee: string
  project: string
}

export const NO_FILTERS: Filters = { priority: 'all', assignee: 'all', project: 'all' }
export const hasFilters = (filters: Filters): boolean => filters.priority !== 'all' || filters.assignee !== 'all' || filters.project !== 'all'
/** How many of the three filters have a choice: what the filter button says, from none to three. */
export const filterCount = (filters: Filters): number => [filters.priority, filters.assignee, filters.project].filter((choice) => choice !== 'all').length

/** Whether an effective priority is the one a filter names; a word this page does not know counts as none, as its icon does. */
const matchesPriority = (priority: ShownPriority | undefined, filter: PriorityFilter): boolean => filter === 'all' || (priority === undefined || priority === 'unknown' ? 'none' : priority) === filter

/** The names of the people the tasks are held by, in the order they first appear. */
export function assigneesOf(items: ReadonlyArray<{ assignee?: string | undefined }>): readonly string[] {
  const names: string[] = []
  for (const { assignee } of items) if (assignee !== undefined && !names.includes(assignee)) names.push(assignee)
  return names
}

const matchesAssignee = (assignee: string | undefined, filter: string): boolean => filter === 'all' || (filter === 'none' ? assignee === undefined : assignee === filter)

export const tasksMatching = (tasks: readonly Task[], filters: Filters): readonly Task[] =>
  tasks.filter(
    ({ ticket, project }) =>
      matchesPriority(ticket.effectivePriority, filters.priority) &&
      matchesAssignee(ticket.assignee, filters.assignee) &&
      (filters.project === 'all' || (filters.project === 'none' ? project === undefined : project?.key === filters.project)),
  )

/** A project is kept by the priority and the assignee, and by the project filter when it names this one (a task in no project is no project). */
export const projectsMatching = (projects: readonly Project[], filters: Filters): readonly Project[] =>
  projects.filter(({ epic, key }) => matchesPriority(epic.effectivePriority, filters.priority) && matchesAssignee(epic.assignee, filters.assignee) && (filters.project === 'all' || filters.project === key))

const rankOf = (status: ShownStatus): number => STATE_ORDER.indexOf(status)

/** Highest priority first, and the order the nodes gave inside one priority. */
const byPriority = <T>(items: readonly T[], priorityOf: (item: T) => ShownPriority | undefined): readonly T[] =>
  items
    .map((item, index) => ({ item, index }))
    .sort((a, b) => levelOf(priorityOf(b.item)) - levelOf(priorityOf(a.item)) || a.index - b.index)
    .map(({ item }) => item)

export interface StateGroup {
  state: ShownStatus
  tasks: readonly Task[]
}

/** The tasks that are in one state, highest priority first. */
const inState = (tasks: readonly Task[], state: ShownStatus): readonly Task[] => byPriority(tasks.filter(({ ticket }) => ticket.status === state), ({ ticket }) => ticket.effectivePriority)

/** The tasks in a group for each state that has one, in `STATE_ORDER`, each group with its highest priority first. */
export function groupsOf(tasks: readonly Task[]): readonly StateGroup[] {
  return STATE_ORDER.map((state) => ({ state, tasks: inState(tasks, state) })).filter((group) => group.tasks.length > 0)
}

/** The states the board has a column for: what is being worked on to what waits; the finished ones are added when asked for. */
export const BOARD_STATES: readonly ShownStatus[] = ['inProgress', 'release', 'next', 'backlog']

/** How many items one column of the board shows; the rest are counted. */
export const BOARD_MOST = 40

/**
 * The columns of the board: one for each state of `BOARD_STATES` (an empty one is still a column), the finished ones after them when `showDone`, and a column for a state this page
 * does not know only when a task is in it, so that no task is left off the board.
 */
export function columnsOf(tasks: readonly Task[], showDone: boolean): readonly StateGroup[] {
  const states: ShownStatus[] = [...BOARD_STATES, ...(showDone ? (['done'] as const) : [])]
  if (tasks.some(({ ticket }) => ticket.status === 'unknown')) states.push('unknown')
  return states.map((state) => ({ state, tasks: inState(tasks, state) }))
}

/** The tasks of a project, in the order the nodes gave (a task has the project of its parent epic). */
export const tasksOfProject = (tasks: readonly Task[], project: string): readonly Task[] => tasks.filter((task) => task.project?.key === project)

/** Whether every task of a project is done (n of n, with at least one task): a finished project is in no list of projects. */
export const isFinished = (project: Project): boolean => {
  const { done, total } = progressOf(project.epic)
  return total > 0 && done === total
}

/** The projects by state, then by priority, highest first, without the finished ones. Every list of projects goes through it. */
export const projectRows = (projects: readonly Project[]): readonly Project[] =>
  projects
    .filter((project) => !isFinished(project))
    .map((project, index) => ({ project, index }))
    .sort((a, b) => rankOf(a.project.epic.status) - rankOf(b.project.epic.status) || levelOf(b.project.epic.effectivePriority) - levelOf(a.project.epic.effectivePriority) || a.index - b.index)
    .map(({ project }) => project)

/** How many rows of a group show when `shown` have been asked for, and how many are left. */
export const pageOf = (total: number, shown: number): { visible: number; rest: number; next: number } => {
  const visible = Math.min(total, shown)
  const rest = total - visible
  return { visible, rest, next: Math.min(PAGE, rest) }
}

/** The count on the "tasks" switch: the tasks of the unit that are not done, whatever the filters. */
export const openCount = (tasks: readonly Task[]): number => tasks.filter(({ ticket }) => ticket.status !== 'done').length

export { progressOf }

/** A place a new ticket can be made at: where the node said (`createWith`), and the project it is a child of, when it is one. */
export interface Place {
  /** The `createWith` the node gave: what a `createTicket` names. */
  place: string
  /** The project (by its key) the ticket becomes a child of; none for a ticket in no project. */
  project?: { key: string; title: string }
}

/** A team of the unit that the owner can make a ticket for, with the places the node gave for it. */
export interface Creatable {
  team: string
  places: readonly Place[]
}

/**
 * The teams of the unit a ticket can be made for, and where: a team that gave `createWith` (a ticket in no project) and each of its projects that did. A team that gave none is
 * not offered, and a place is never made up. No team gives none of them for a node that does not take new tickets.
 */
export function creatableOf(teams: readonly TeamTickets[], nodeOf: NodeOf = NO_NODES): readonly Creatable[] {
  const keyFor = keysOf(teams, nodeOf)
  return teams
    .map((team): Creatable => ({
      team: team.team,
      places: [
        ...(team.createWith === undefined ? [] : [{ place: team.createWith }]),
        ...team.epics.flatMap((epic) => (epic.createWith === undefined ? [] : [{ place: epic.createWith, project: { key: keyFor(team.team, epic.ref), title: shortTitle(epic.title) } }])),
      ],
    }))
    .filter((creatable) => creatable.places.length > 0)
}
