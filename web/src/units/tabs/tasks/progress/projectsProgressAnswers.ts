import type { ProjectProgress } from '../../../../../../bindings/ProjectProgress'
import type { ProjectsProgress } from '../../../../../../bindings/ProjectsProgress'
import type { TeamUnavailable } from '../../../../../../bindings/TeamUnavailable'
import { MalformedAnswer } from '../../../../api/malformedAnswer'
import { printable } from '../../../../shared/printable'
import { peerText } from '../../../../shared/peerText'

// The node's answer to `GET /api/orgs/{org}/progress/projects` (docs/protocol.md, "Progress by project"), checked before the tab draws any of it:
// a count the node did not give is never drawn, so an answer that is not what the route promises is a failed read.

/**
 * A project of the answer. `doneCounts` is the tasks done in each window, the most recent first, and nothing when the node gave none: a node of an earlier
 * release does not count them by window, and the screen then draws the done tasks without a split, never a 0 in place of the count.
 */
export type ReadProjectProgress = Omit<ProjectProgress, 'doneIn24Hours' | 'doneCounts'> & { doneCounts: number[] | undefined }
export type ReadProjectsProgress = Omit<ProjectsProgress, 'projects'> & { projects: ReadProjectProgress[] }

type Raw = Record<string, unknown>
/** JSON's objects (and lists, which have none of the fields that are then read and refused); anything else reads as no fields. */
const object = (value: unknown): Raw => (value instanceof Object ? (value as Raw) : {})
const list = (value: unknown, what: string): unknown[] => {
  if (!Array.isArray(value)) throw new MalformedAnswer(`progress ${what}`)
  return value
}
const text = (value: unknown, what: string): string => {
  if (typeof value !== 'string' || value === '') throw new MalformedAnswer(`progress ${what}`)
  return printable(value)
}
/** The most items a window can hold, and so the most tasks that became done: ten reads of 500 events, the node's cut (`cut`). */
const MOST_IN_A_WINDOW = 5000
const count = (value: unknown, most: number, what: string): number => {
  if (!Number.isInteger(value)) throw new MalformedAnswer(`progress ${what}`)
  const whole = value as number
  if (whole < 0 || whole > most) throw new MalformedAnswer(`progress ${what}`)
  return whole
}
const timestamp = (value: unknown, what: string): string => {
  const given = text(value, what)
  if (!Number.isFinite(Date.parse(given))) throw new MalformedAnswer(`progress ${what}`)
  return given
}

/** The ends of the windows, in hours, rising: the first is the last hour, the last how far back the answer reaches. */
function windowHoursOf(value: unknown): number[] {
  const hours = list(value, 'windows').map((one) => count(one, 24 * 7, 'window'))
  // stand-in-ok(index): the first window has none before it, and must be above 0 hours
  if (hours.length === 0 || hours.some((one, index) => one <= (hours[index - 1] ?? 0))) throw new MalformedAnswer('progress windows')
  return hours
}

function projectOf(value: unknown, windows: number): ReadProjectProgress {
  const raw = object(value)
  const counts = list(raw.counts, 'counts').map((one) => count(one, MOST_IN_A_WINDOW, 'count'))
  // A project is listed because it moved: one count for each window, and at least one item.
  if (counts.length !== windows || counts.every((one) => one === 0)) throw new MalformedAnswer('progress counts')
  return { team: text(raw.team, 'team'), project: text(raw.project, 'project'), counts, lastAt: timestamp(raw.lastAt, 'last move'), doneCounts: doneCountsOf(raw, windows) }
}

/** The tasks done in each window: one count for each window, and, when the node also gave their sum for the day, the same sum. */
function doneCountsOf(raw: Raw, windows: number): number[] | undefined {
  const inDay = raw.doneIn24Hours === undefined ? undefined : count(raw.doneIn24Hours, MOST_IN_A_WINDOW, 'done tasks')
  if (raw.doneCounts === undefined) return undefined
  const counts = list(raw.doneCounts, 'done counts').map((one) => count(one, MOST_IN_A_WINDOW, 'done count'))
  if (counts.length !== windows || (inDay !== undefined && counts.reduce((sum, one) => sum + one, 0) !== inDay)) throw new MalformedAnswer('progress done counts')
  return counts
}

function unavailableOf(value: unknown): TeamUnavailable {
  const raw = object(value)
  return { team: text(raw.team, 'team'), reason: peerText(text(raw.reason, 'reason')) }
}

export function readProjectsProgress(value: unknown): ReadProjectsProgress {
  const raw = object(value)
  const windowHours = windowHoursOf(raw.windowHours)
  const projects = list(raw.projects, 'projects').map((one) => projectOf(one, windowHours.length))
  if (new Set(projects.map((one) => `${one.team}/${one.project}`)).size !== projects.length) throw new MalformedAnswer('progress project twice')
  return {
    org: text(raw.org, 'org'),
    generatedAt: timestamp(raw.generatedAt, 'time'),
    windowHours,
    projects,
    unavailable: list(raw.unavailable, 'unavailable').map(unavailableOf),
    ...(raw.cut === undefined ? {} : { cut: list(raw.cut, 'cut').map((one) => text(one, 'cut team')) }),
  }
}
