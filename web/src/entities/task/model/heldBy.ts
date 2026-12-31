import type { OrgTicketsAnswer } from '@/api/ticketsAnswers'
import { itemsOf, type Task } from './items'

/** The states a member's tasks are listed in, in this order. Every other state is not held in the sense of the page (the backlog is only counted). */
const HELD_STATES = ['inProgress', 'release', 'next'] as const

const stateRank = ({ ticket }: Task): number => (HELD_STATES as readonly string[]).indexOf(ticket.status)

/** The tasks of one project, or of no project (`project` is undefined), in the order the nodes gave them. */
export interface HeldGroup {
  project: { key: string; title: string } | undefined
  tasks: readonly Task[]
}

/** The tasks of one team's board that the member holds in the backlog, with the name that team gives them: a number, and what the tasks tab narrows to by that name. */
export interface BacklogOf {
  team: string
  name: string
  count: number
}

export interface Held {
  groups: readonly HeldGroup[]
  /** The board's entries, including the parents of the member's tasks. */
  board: ReturnType<typeof itemsOf>
  /** The tasks they hold in the backlog, by team: only counted here, the list of them is the tasks tab's. */
  backlog: readonly BacklogOf[]
  /** The teams the member is named in that the answer does not give: what they hold there is not known, and the page says so. */
  unread: readonly string[]
}

/**
 * The tasks one member holds: a ticket is theirs when its assignee is the name its team's runtime gives them (`names`, a team's key `org/team` to that name), which is the
 * node's join and not a match on labels. A team that does not name them has no task of theirs counted, and a team the member is named in that the answer lacks is `unread`.
 */
export function heldBy(answer: OrgTicketsAnswer, names: ReadonlyMap<string, string>): Held {
  const mine = (task: Task): boolean => task.ticket.assignee !== undefined && task.ticket.assignee === names.get(`${answer.org}/${task.team}`)
  const answered = new Set(answer.teams.map((team) => team.team))
  const board = itemsOf(answer.teams)
  const held = board.tasks.filter(mine)
  const groups = new Map<string, HeldGroup>()
  for (const task of held.filter(({ ticket }) => (HELD_STATES as readonly string[]).includes(ticket.status))) {
    const key = task.project === undefined ? '' : task.project.key
    const group = groups.get(key) ?? { project: task.project, tasks: [] }
    groups.set(key, { ...group, tasks: [...group.tasks, task].toSorted((a, b) => stateRank(a) - stateRank(b)) })
  }
  // A project's tasks come first in the order the nodes gave the projects; the tasks in no project come last.
  const ordered = [...groups.values()].toSorted((a, b) => Number(a.project === undefined) - Number(b.project === undefined))
  const unread = [...names.keys()].flatMap((key) => (key.startsWith(`${answer.org}/`) && !answered.has(key.slice(answer.org.length + 1)) ? [key.slice(answer.org.length + 1)] : []))
  const backlog = answer.teams.flatMap(({ team }): BacklogOf[] => {
    const name = names.get(`${answer.org}/${team}`)
    const count = held.filter((task) => task.team === team && task.ticket.status === 'backlog').length
    return name === undefined || count === 0 ? [] : [{ team, name, count }]
  })
  return { groups: ordered, backlog, unread, board }
}
