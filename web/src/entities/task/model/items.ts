// What a task and a project are, from the nodes' answers. The node gave each ticket its state and its effective priority, and nothing here works out either.
import type { ShownEpic, ShownPriority, ShownTicket, TeamTickets } from '@/api/ticketsAnswers'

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

/** How the teams' copies of one item are taken: as one row (`merged`, a unit's tabs) or one row for each team that lists it (`perTeam`, the person page, where a name is a team's). */
export type Copies = 'merged' | 'perTeam'

const refsOf = (team: TeamTickets): readonly string[] => [...team.epics.flatMap((epic) => [epic.ref, ...epic.children.map((child) => child.ref)]), ...team.withoutEpic.map((ticket) => ticket.ref)]

/**
 * The key of each team's reference: that of the first team, in the given order, that lists the same item, so that every team's copy of an item has one key.
 * Two references are one item when the strings are equal, whichever team and whichever node answered (docs/protocol.md, "Item references"): the org's runtimes
 * write one string for one item, so teams that read one board from two nodes list its items once.
 */
export function keysOf(teams: readonly TeamTickets[], copies: Copies): (team: string, ref: string) => string {
  if (copies === 'perTeam') return keyOf
  const first = new Map<string, string>()
  for (const team of teams) {
    for (const ref of refsOf(team)) {
      if (!first.has(ref)) first.set(ref, keyOf(team.team, ref))
    }
  }
  return (team, ref) => first.get(ref) ?? keyOf(team, ref)
}

const withTeam = (teams: readonly string[], team: string): readonly string[] => (teams.includes(team) ? teams : [...teams, team])

/**
 * The tasks of the teams (the children of each project, then the tickets in no project) and the projects, each once and in the order the nodes first gave
 * it: an item that several teams list (`keysOf`) is one row that names them all and draws the first team's answer.
 */
export function itemsOf(teams: readonly TeamTickets[], copies: Copies = 'perTeam'): { tasks: readonly Task[]; projects: readonly Project[] } {
  const keyFor = keysOf(teams, copies)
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
