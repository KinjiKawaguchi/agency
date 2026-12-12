import { describe, expect, it } from 'vitest'
import type { ProjectsProgress } from '../../../../../../bindings/ProjectsProgress'
import type { ShownEpic, ShownTicket } from '../../../../api/ticketsAnswers'
import { keyOf, type Project } from '../taskModel'
import type { ReadProjectsProgress } from './projectsProgressAnswers'
import { isInPicked, progressRows, scaleOf, spansOf, STALLED_HOURS, taskParts, windowSum, type ProgressRow } from './progressModel'

const pr = (number: number) => ({ number, repo: 'acme/app', title: `feat: change ${number}` })
const child = (ref: string, numbers: number[] = []): ShownTicket => ({ ref, title: ref, status: 'next', pullRequests: numbers.map(pr) })
function projectOf(team: string, ref: string, status: ShownEpic['status'] = 'inProgress', children: ShownTicket[] = [], numbers: number[] = []): Project {
  const epic = { ref, title: `Epic: ${ref} title`, status, pullRequests: numbers.map(pr), children }
  return { key: keyOf(team, ref), team, teams: [team], epic, listings: [{ team, epic }] }
}
const NOW = '2026-11-24T12:00:00Z'
const ago = (seconds: number) => new Date(Date.parse(NOW) - seconds * 1000).toISOString().replace('.000Z', 'Z')
const answerOf = (projects: ProjectsProgress['projects'], unavailable: ProjectsProgress['unavailable'] = []): ProjectsProgress => ({ org: 'acme', generatedAt: NOW, windowHours: [1, 3, 5, 12, 24], projects, unavailable })

describe('the rows of the progress bars', () => {
  it('give a project that several teams list the counts of the first of them, in the unit’s order, that was read and lists it', () => {
    const one = projectOf('dev', 'app#1')
    const shared: Project = { ...one, teams: ['dev', 'mobile', 'web'], listings: [...one.listings, { team: 'mobile', epic: one.epic }, { team: 'web', epic: one.epic }] }
    const mobile = { team: 'mobile', project: 'app#1', counts: [1, 0, 0, 0, 0], lastAt: ago(600), doneIn24Hours: 0 }
    const web = { team: 'web', project: 'app#1', counts: [0, 4, 0, 0, 0], lastAt: ago(5000), doneIn24Hours: 0 }
    expect(progressRows([shared], answerOf([web, mobile])).map(({ counts }) => counts)).toEqual([[1, 0, 0, 0, 0]])
    expect(progressRows([shared], answerOf([web, mobile], [{ team: 'mobile', reason: 'down' }])).map(({ counts }) => counts)).toEqual([[0, 4, 0, 0, 0]])
    expect(progressRows([shared], answerOf([], [{ team: 'dev', reason: 'down' }])).map(({ counts }) => counts)).toEqual([[0, 0, 0, 0, 0]])
    const unread = answerOf([web], ['dev', 'mobile', 'web'].map((team) => ({ team, reason: 'down' })))
    expect(progressRows([shared], unread).map(({ counts, isStalled }) => [counts, isStalled])).toEqual([[undefined, false]])
  })

  it('carry the priority the node gave each project, and none for one it gave none', () => {
    const high: Project = { ...projectOf('app', 'app#1'), epic: { ...projectOf('app', 'app#1').epic, effectivePriority: 'high' } }
    const rows = progressRows([high, projectOf('app', 'app#2')], answerOf([]))
    expect(rows.map(({ key, priority }) => [key, priority])).toEqual([['app/app#1', 'high'], ['app/app#2', undefined]])
  })

  it('carry the tasks of each project as the tickets give them and the tasks done in the day as the node gave them, 0 for a project it does not list and nothing for a team it could not read', () => {
    const done = (ref: string): ShownTicket => ({ ...child(ref), status: 'done' })
    const one = projectOf('app', 'app#1', 'inProgress', [done('app#2'), done('app#3'), child('app#4')])
    const listed = { team: 'app', project: 'app#1', counts: [1, 0, 0, 0, 0], lastAt: ago(60), doneIn24Hours: 2 }
    expect(progressRows([one], answerOf([listed]))[0]).toMatchObject({ tasks: { done: 2, total: 3 }, doneIn24Hours: 2 })
    expect(progressRows([one], answerOf([]))[0]).toMatchObject({ tasks: { done: 2, total: 3 }, doneIn24Hours: 0 })
    expect(progressRows([one], answerOf([], [{ team: 'app', reason: 'down' }]))[0]).toMatchObject({ doneIn24Hours: undefined })
  })

  it('give no count of the day to any row when the node, of an older release, gave none for a project, not a 0 for the ones it does not list', () => {
    const one = projectOf('app', 'app#1')
    const { doneIn24Hours: _unused, ...older } = { team: 'app', project: 'app#1', counts: [1, 0, 0, 0, 0], lastAt: ago(60), doneIn24Hours: 0 }
    const answer: ReadProjectsProgress = { ...answerOf([]), projects: [{ ...older, doneIn24Hours: undefined }] }
    const rows = progressRows([one, projectOf('app', 'app#2')], answer)
    expect(rows.map((row) => row.doneIn24Hours)).toEqual([undefined, undefined])
    expect(rows.map((row) => row.counts)).toEqual([[1, 0, 0, 0, 0], [0, 0, 0, 0, 0]])
  })

  it('put the projects that moved first, the most recent first, then the others in the order of the project list, with zeros the node meant', () => {
    const projects = [projectOf('app', 'app#1', 'next'), projectOf('app', 'app#2'), projectOf('app', 'app#3'), projectOf('web', 'web#1')]
    const rows = progressRows(projects, answerOf([
      { team: 'app', project: 'app#3', counts: [0, 2, 0, 0, 0], lastAt: ago(7200), doneIn24Hours: 0 },
      { team: 'web', project: 'web#1', counts: [1, 0, 0, 0, 1], lastAt: ago(60), doneIn24Hours: 0 },
    ]))
    expect(rows.map((row) => row.key)).toEqual(['web/web#1', 'app/app#3', 'app/app#2', 'app/app#1'])
    expect(rows[0]).toMatchObject({ ref: 'web#1', title: 'web#1 title', counts: [1, 0, 0, 0, 1], total: 2, sinceSeconds: 60, isStalled: false })
    expect(rows[2]).toMatchObject({ counts: [0, 0, 0, 0, 0], total: 0, sinceSeconds: undefined, isStalled: true })
  })

  it('join a project of the answer to the one of the same team and reference only', () => {
    const rows = progressRows([projectOf('app', 'x#1')], answerOf([{ team: 'web', project: 'x#1', counts: [1, 0, 0, 0, 0], lastAt: ago(60), doneIn24Hours: 0 }]))
    expect(rows[0]?.total).toBe(0)
  })

  it('say a project stalled from the stall hours on, not a second before', () => {
    const at = (seconds: number) => progressRows([projectOf('app', 'app#1')], answerOf([{ team: 'app', project: 'app#1', counts: [0, 0, 1, 0, 0], lastAt: ago(seconds), doneIn24Hours: 0 }]))[0]
    expect(at(STALLED_HOURS * 3600 - 1)?.isStalled).toBe(false)
    expect(at(STALLED_HOURS * 3600)?.isStalled).toBe(true)
  })

  it('draw no count for a team whose progress was not read, and never call it stalled', () => {
    const rows = progressRows([projectOf('site', 'site#1')], answerOf([], [{ team: 'site', reason: 'the team node did not answer' }]))
    expect(rows[0]).toMatchObject({ counts: undefined, total: 0, sinceSeconds: undefined, isStalled: false })
  })

  it('count each open pull request of the project and its tasks once', () => {
    const project = projectOf('app', 'app#1', 'inProgress', [child('app#2', [41, 42]), child('app#3', [42])], [40])
    expect(progressRows([project], answerOf([]))[0]?.waiting).toBe(3)
  })
})

const row = (counts: number[] | undefined, isStalled = false): ProgressRow => ({ key: 'k', team: 'app', ref: 'r', title: 't', priority: undefined, counts, total: (counts ?? []).reduce((sum, one) => sum + one, 0), sinceSeconds: undefined, isStalled, waiting: 0, tasks: { done: 0, total: 0 }, doneIn24Hours: undefined })

describe('the tasks of a project as the parts of one bar', () => {
  it('split the done tasks into the ones before the day and the ones in it, and leave the rest', () => {
    expect(taskParts({ done: 9, total: 14 }, 3)).toEqual({ before: 6, day: 3, rest: 5, whole: 14 })
    expect(taskParts({ done: 4, total: 4 }, 0)).toEqual({ before: 4, day: 0, rest: 0, whole: 4 })
  })

  it('hold the part in the day to the tasks that are done, since the two answers are read at different times', () => {
    expect(taskParts({ done: 2, total: 5 }, 7)).toEqual({ before: 0, day: 2, rest: 3, whole: 5 })
  })

  it('draw no more than the whole when more tasks are done than the tickets count', () => {
    expect(taskParts({ done: 6, total: 4 }, 1)).toEqual({ before: 5, day: 1, rest: 0, whole: 6 })
  })
})

describe('a pick on the bars', () => {
  it('keeps the rows with items in the picked window, or the stalled ones, and keeps everything when nothing is picked', () => {
    expect(isInPicked(row([0, 1, 0, 0, 0]), { kind: 'window', index: 1 })).toBe(true)
    expect(isInPicked(row([1, 0, 0, 0, 0]), { kind: 'window', index: 1 })).toBe(false)
    expect(isInPicked(row(undefined), { kind: 'window', index: 1 })).toBe(false)
    expect(isInPicked(row([1, 0, 0, 0, 0], true), { kind: 'stalled' })).toBe(true)
    expect(isInPicked(row([1, 0, 0, 0, 0], false), { kind: 'stalled' })).toBe(false)
    expect(isInPicked(row(undefined), undefined)).toBe(true)
  })

  it('adds up a window over the rows that were read', () => {
    expect(windowSum([row([0, 2, 0, 0, 0]), row([0, 3, 1, 0, 0]), row([1, 0, 0, 0, 0]), row(undefined)], 1)).toEqual({ items: 5, projects: 2 })
  })
})

describe('the scale and the windows', () => {
  it('draw every bar against the longest, and an empty list against 1', () => {
    expect(scaleOf([row([1, 0, 0, 0, 0]), row([3, 4, 0, 0, 0])])).toBe(7)
    expect(scaleOf([row([0, 0, 0, 0, 0])])).toBe(1)
  })

  it('are spans from the end of the one before', () => {
    expect(spansOf([1, 3, 5, 12, 24])).toEqual([[0, 1], [1, 3], [3, 5], [5, 12], [12, 24]])
  })
})
