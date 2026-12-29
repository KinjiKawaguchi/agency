// What the bars of the projects say (#2029): each project of the unit with how far it moved in the windows the node counted, joined with the
// projects of the tickets by team and item reference. Nothing here counts progress; the node did (docs/protocol.md, "Progress by project").
import type { ShownPriority } from '@/api/ticketsAnswers'
import type { ReadProjectsProgress } from './projectsProgressAnswers'
import { keyOf, shortTitle, type Project } from '@/entities/task'
import { progressOf, projectRows } from '../taskModel'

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
  /** Whether the node's progress of the project's team was read; a team that was not read has no last move and no split of its done tasks. */
  isRead: boolean
  /** How long ago the last item was, by the node's clock; nothing when there was none in the windows, or the team was not read. */
  sinceSeconds: number | undefined
  /** Read, and nothing for `STALLED_HOURS` or more. */
  isStalled: boolean
  /** The open pull requests of the project and its tasks. */
  waiting: number
  /** The project's tasks as the one bar: all of them, the done ones, and when each became done. */
  bar: TaskBar
}

/** A project's tasks as the parts of its one bar: the frame is all of them, the done ones fill it from the left. */
export interface TaskBar {
  /** All the project's tasks, as the tickets give them. */
  whole: number
  /** The done ones, as the tickets give them. */
  done: number
  /** The done tasks that became done in each window, the most recent first, held to `done`; nothing when the node gave none (a team not read, or a node of an earlier release). */
  byWindow: readonly number[] | undefined
  /** The done tasks that became done before the windows (gray); every done task when there is no split. */
  before: number
}

/**
 * The bar of a project's tasks. The node's counts and the tickets are read at different times, so the counts are taken from the most recent window back and
 * held to the tasks the tickets say are done: a count above them draws as all of the done tasks, and the rest of the done tasks are the ones before the windows.
 */
export function taskBarOf(tasks: { done: number; total: number }, doneCounts: readonly number[] | undefined): TaskBar {
  if (doneCounts === undefined) return { whole: tasks.total, done: tasks.done, byWindow: undefined, before: tasks.done }
  const held = doneCounts.reduce<{ counts: number[]; left: number }>(
    (soFar, counted) => {
      const taken = Math.min(counted, soFar.left)
      return { counts: [...soFar.counts, taken], left: soFar.left - taken }
    },
    { counts: [], left: tasks.done },
  )
  return { whole: tasks.total, done: tasks.done, byWindow: held.counts, before: held.left }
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
  // A node of an earlier release gives no tasks done by window for any project: then no row has a split, since a 0 for a project it does not list would be a guess.
  const isSplit = answer.projects.every((one) => one.doneCounts !== undefined)
  const unread = new Set(answer.unavailable.map((one) => one.team))
  const moved = new Map(answer.projects.map((one) => [keyOf(one.team, one.project), one]))
  const generated = Date.parse(answer.generatedAt)
  const rows = projectRows(projects).map((project): ProgressRow => {
    const readBy = project.teams.filter((team) => !unread.has(team))
    const found = readBy.map((team) => moved.get(keyOf(team, project.epic.ref))).find((one) => one !== undefined)
    const isRead = readBy.length > 0
    const sinceSeconds = found === undefined ? undefined : Math.max(0, Math.round((generated - Date.parse(found.lastAt)) / 1000))
    // A project the node does not list had no item in any window, so no task became done in them: its zeros are the node's answer, not a stand-in.
    const doneCounts = !isRead || !isSplit ? undefined : (found?.doneCounts ?? answer.windowHours.map(() => 0))
    return {
      key: project.key,
      team: project.team,
      ref: project.epic.ref,
      title: shortTitle(project.epic.title),
      priority: project.epic.effectivePriority,
      isRead,
      sinceSeconds,
      isStalled: isRead && (sinceSeconds === undefined || sinceSeconds >= STALLED_HOURS * HOUR_SECONDS),
      waiting: openPullRequests(project),
      bar: taskBarOf(progressOf(project.epic), doneCounts),
    }
  })
  const lastOf = (row: ProgressRow): number => (row.sinceSeconds === undefined ? Infinity : row.sinceSeconds)
  // A stable sort: rows that did not move keep the order of the project list.
  return [...rows].sort((one, other) => lastOf(one) - lastOf(other))
}

/** Whether a row is in what was picked: it has tasks done in the picked window, or it stalled. Everything is in when nothing is picked. */
export function isInPicked(row: ProgressRow, picked: Picked | undefined): boolean {
  if (picked === undefined) return true
  if (picked.kind === 'stalled') return row.isStalled
  return (row.bar.byWindow?.[picked.index] ?? 0) > 0 // stand-in-ok(index): a row with no split has no tasks done by window, so it is not in a picked window
}

/** What a picked window holds over the rows: the tasks done in it and the projects that have any. A row with no split adds nothing. */
export function windowSum(rows: readonly ProgressRow[], index: number): { tasks: number; projects: number } {
  const inWindow = rows.map((row) => row.bar.byWindow?.[index] ?? 0) // stand-in-ok(index): a row with no split adds no task to a window
  return { tasks: inWindow.reduce((sum, one) => sum + one, 0), projects: inWindow.filter((one) => one > 0).length }
}

/** The windows as spans of hours before the answer, the most recent first: [0, 1], [1, 3], ... from the ends the node gave. */
export const spansOf = (windowHours: readonly number[]): ReadonlyArray<readonly [number, number]> =>
  windowHours.map((end, index) => [index === 0 ? 0 : (windowHours[index - 1] as number), end] as const)
