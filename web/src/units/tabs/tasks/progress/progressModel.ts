// What the bars of the projects say (#2029): each project of the unit with how far it moved in the windows the node counted, joined with the
// projects of the tickets by team and item reference. Nothing here counts progress; the node did (docs/protocol.md, "Progress by project").
import type { ShownPriority } from '../../../../api/ticketsAnswers'
import type { ReadProjectsProgress } from './projectsProgressAnswers'
import { keyOf, progressOf, projectRows, shortTitle, type Project } from '../taskModel'

/**
 * How long a project may go without a progress item before its row says so (the amber time and ring). The node gives the windows but not this: it is
 * the client's, named here once.
 */
export const STALLED_HOURS = 3
const HOUR_SECONDS = 3600

export interface ProgressRow {
  key: string
  team: string
  ref: string
  title: string
  /** The priority the node gave the project: the owner's own, or the one it takes from its work. */
  priority: ShownPriority | undefined
  /** One count for each window, the most recent first; nothing when its team's progress could not be read. */
  counts: readonly number[] | undefined
  total: number
  /** How long ago the last item was, by the node's clock; nothing when there was none in the windows, or the team was not read. */
  sinceSeconds: number | undefined
  /** Read, and nothing for `STALLED_HOURS` or more. */
  isStalled: boolean
  /** The open pull requests of the project and its tasks. */
  waiting: number
  /** The project's tasks that are done, and all of them, as the tickets give them. */
  tasks: { done: number; total: number }
  /** The tasks of the project that became done in the 24 hours, as the progress answer gives them (0 for a project it does not list); nothing when its team was not read. */
  doneIn24Hours: number | undefined
}

/** A project's tasks as the parts of one bar: the done ones before the last 24 hours, the done ones in it, and the rest. The two answers are read at different times, so the part in the day is held to the done tasks the tickets give, and the whole to at least those. */
export function taskParts(tasks: { done: number; total: number }, inDay: number): { before: number; day: number; rest: number; whole: number } {
  const day = Math.min(inDay, tasks.done)
  const whole = Math.max(tasks.total, tasks.done)
  return { before: tasks.done - day, day, rest: whole - tasks.done, whole }
}

/** What the owner picked on the bars: one window, or the projects that stalled. */
export type Picked = { kind: 'window'; index: number } | { kind: 'stalled' }

const openPullRequests = (project: Project): number => {
  const all = [project.epic, ...project.epic.children].flatMap((ticket) => ticket.pullRequests.map((one) => `${one.repo}#${one.number}`))
  return new Set(all).size
}

/**
 * The rows, in the order the owner reads them: the projects that moved, the most recent first, then the others in the order of the project list (state,
 * then priority). A project the answer does not list moved in none of the windows: the node lists only the ones that did. A project that several teams
 * list is one row: it is read when any of those teams was, and it has the counts of the first of them, in the unit's order, whose answer lists it.
 */
export function progressRows(projects: readonly Project[], answer: ReadProjectsProgress): readonly ProgressRow[] {
  // A node of an older release gives no count of the tasks done in the day for any project: then no row has one, since a 0 for a project it does not list would be a guess.
  const isDayCounted = answer.projects.every((one) => one.doneIn24Hours !== undefined)
  const unread = new Set(answer.unavailable.map((one) => one.team))
  const moved = new Map(answer.projects.map((one) => [keyOf(one.team, one.project), one]))
  const generated = Date.parse(answer.generatedAt)
  const rows = projectRows(projects).map((project): ProgressRow => {
    const readBy = project.teams.filter((team) => !unread.has(team))
    const found = readBy.map((team) => moved.get(keyOf(team, project.epic.ref))).find((one) => one !== undefined)
    const isRead = readBy.length > 0
    // A project the node does not list had no item in any window: its zeros are the node's answer, not a stand-in.
    const counts = !isRead ? undefined : found === undefined ? answer.windowHours.map(() => 0) : found.counts
    const sinceSeconds = found === undefined ? undefined : Math.max(0, Math.round((generated - Date.parse(found.lastAt)) / 1000))
    return {
      key: project.key,
      team: project.team,
      ref: project.epic.ref,
      title: shortTitle(project.epic.title),
      priority: project.epic.effectivePriority,
      counts,
      total: counts === undefined ? 0 : counts.reduce((sum, one) => sum + one, 0),
      sinceSeconds,
      isStalled: isRead && (sinceSeconds === undefined || sinceSeconds >= STALLED_HOURS * HOUR_SECONDS),
      waiting: openPullRequests(project),
      tasks: progressOf(project.epic),
      doneIn24Hours: !isRead || !isDayCounted ? undefined : (found?.doneIn24Hours ?? 0), // stand-in-ok(sparse): the node lists only a project with a progress item in the 24 hours, so one it does not list had no task become done in them: 0 is what it says
    }
  })
  const lastOf = (row: ProgressRow): number => (row.sinceSeconds === undefined ? Infinity : row.sinceSeconds)
  // A stable sort: rows that did not move keep the order of the project list.
  return [...rows].sort((one, other) => lastOf(one) - lastOf(other))
}

/** The longest total of the rows, which every bar is drawn against so that lengths compare; at least 1, so that an empty bar has a scale. */
export const scaleOf = (rows: readonly ProgressRow[]): number => Math.max(1, ...rows.map((row) => row.total))

/** Whether a row is in what was picked: it has items in the picked window, or it stalled. Everything is in when nothing is picked. */
export function isInPicked(row: ProgressRow, picked: Picked | undefined): boolean {
  if (picked === undefined) return true
  if (picked.kind === 'stalled') return row.isStalled
  return row.counts !== undefined && (row.counts[picked.index] as number) > 0
}

/** What a picked window holds over the rows that were read: its items and the projects that have any. A row whose team was not read adds nothing. */
export function windowSum(rows: readonly ProgressRow[], index: number): { items: number; projects: number } {
  const inWindow = rows.flatMap((row) => {
    const counted = row.counts?.[index]
    return counted === undefined ? [] : [counted]
  })
  return { items: inWindow.reduce((sum, one) => sum + one, 0), projects: inWindow.filter((one) => one > 0).length }
}

/** The windows as spans of hours before the answer, the most recent first: [0, 1], [1, 3], ... from the ends the node gave. */
export const spansOf = (windowHours: readonly number[]): ReadonlyArray<readonly [number, number]> =>
  windowHours.map((end, index) => [index === 0 ? 0 : (windowHours[index - 1] as number), end] as const)
