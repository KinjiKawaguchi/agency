import { describe, expect, it } from 'vitest'
import type { ProjectsProgress } from '../../../../../../bindings/ProjectsProgress'
import type { ShownEpic, ShownTicket } from '../../../../api/ticketsAnswers'
import { keyOf, type Project } from '../taskModel'
import type { ReadProjectsProgress } from './projectsProgressAnswers'
import { isInPicked, progressRows, spansOf, STALLED_HOURS, taskBarOf, windowSum, type ProgressRow } from './progressModel'

const pr = (number: number) => ({ number, repo: 'acme/app', title: `feat: change ${number}` })
const child = (ref: string, numbers: number[] = []): ShownTicket => ({ ref, title: ref, status: 'next', pullRequests: numbers.map(pr) })
function projectOf(team: string, ref: string, status: ShownEpic['status'] = 'inProgress', children: ShownTicket[] = [], numbers: number[] = []): Project {
  const epic = { ref, title: `Epic: ${ref} title`, status, pullRequests: numbers.map(pr), children }
  return { key: keyOf(team, ref), team, teams: [team], epic, listings: [{ team, epic }] }
}
const NOW = '2026-11-24T12:00:00Z'
const ago = (seconds: number) => new Date(Date.parse(NOW) - seconds * 1000).toISOString().replace('.000Z', 'Z')
type Listed = { team: string; project: string; counts: number[]; lastAt: string; doneCounts?: number[] }
const NONE = [0, 0, 0, 0, 0]
const listed = (team: string, project: string, counts: number[], lastAt: string, doneCounts: number[] = NONE): Listed => ({ team, project, counts, lastAt, doneCounts })
const answerOf = (projects: Listed[], unavailable: ProjectsProgress['unavailable'] = []): ReadProjectsProgress => ({ org: 'acme', generatedAt: NOW, windowHours: [1, 3, 5, 12, 24], projects: projects.map((one) => ({ doneCounts: undefined, ...one })), unavailable })

describe('the rows of the progress bars', () => {
  it('give a project that several teams list the done tasks of the first of them, in the unit’s order, that was read and lists it', () => {
    const done = (ref: string): ShownTicket => ({ ...child(ref), status: 'done' })
    const one = projectOf('dev', 'app#1', 'inProgress', [done('app#2'), done('app#3'), done('app#4'), child('app#5')])
    const shared: Project = { ...one, teams: ['dev', 'mobile', 'web'], listings: [...one.listings, { team: 'mobile', epic: one.epic }, { team: 'web', epic: one.epic }] }
    const mobile = listed('mobile', 'app#1', [1, 0, 0, 0, 0], ago(600), [1, 0, 0, 0, 0])
    const web = listed('web', 'app#1', [0, 4, 0, 0, 0], ago(5000), [0, 2, 0, 0, 0])
    const byWindow = (answer: ReadProjectsProgress) => progressRows([shared], answer).map(({ bar }) => bar.byWindow)
    expect(byWindow(answerOf([web, mobile]))).toEqual([[1, 0, 0, 0, 0]])
    expect(byWindow(answerOf([web, mobile], [{ team: 'mobile', reason: 'down' }]))).toEqual([[0, 2, 0, 0, 0]])
    expect(byWindow(answerOf([], [{ team: 'dev', reason: 'down' }]))).toEqual([NONE])
    const unread = answerOf([web], ['dev', 'mobile', 'web'].map((team) => ({ team, reason: 'down' })))
    expect(progressRows([shared], unread).map(({ isRead, isStalled, bar }) => [isRead, isStalled, bar.byWindow])).toEqual([[false, false, undefined]])
  })

  it('carry the priority the node gave each project, and none for one it gave none', () => {
    const high: Project = { ...projectOf('app', 'app#1'), epic: { ...projectOf('app', 'app#1').epic, effectivePriority: 'high' } }
    const rows = progressRows([high, projectOf('app', 'app#2')], answerOf([]))
    expect(rows.map(({ key, priority }) => [key, priority])).toEqual([['app/app#1', 'high'], ['app/app#2', undefined]])
  })

  it('carry the tasks of each project as the tickets give them and when each became done as the node gave it, 0 for a project it does not list and nothing for a team it could not read', () => {
    const done = (ref: string): ShownTicket => ({ ...child(ref), status: 'done' })
    const one = projectOf('app', 'app#1', 'inProgress', [done('app#2'), done('app#3'), child('app#4')])
    const bar = (answer: ReadProjectsProgress) => progressRows([one], answer)[0]?.bar
    expect(bar(answerOf([listed('app', 'app#1', [1, 0, 0, 0, 0], ago(60), [1, 0, 0, 0, 0])]))).toEqual({ whole: 3, done: 2, byWindow: [1, 0, 0, 0, 0], before: 1 })
    expect(bar(answerOf([]))).toEqual({ whole: 3, done: 2, byWindow: NONE, before: 2 })
    expect(bar(answerOf([], [{ team: 'app', reason: 'down' }]))).toEqual({ whole: 3, done: 2, byWindow: undefined, before: 2 })
  })

  it('give no split to any row when the node, of an earlier release, gave none for a project, not a 0 for the ones it does not list', () => {
    const done: ShownTicket = { ...child('app#9'), status: 'done' }
    const one = projectOf('app', 'app#1', 'inProgress', [done, child('app#8')])
    const answer = answerOf([{ team: 'app', project: 'app#1', counts: [1, 0, 0, 0, 0], lastAt: ago(60) }])
    const rows = progressRows([one, projectOf('app', 'app#2')], answer)
    expect(rows.map((row) => row.bar.byWindow)).toEqual([undefined, undefined])
    expect(rows.map((row) => row.bar.before)).toEqual([1, 0])
    expect(progressRows([one], answer)[0]?.bar).toEqual({ whole: 2, done: 1, byWindow: undefined, before: 1 })
  })

  it('put the projects that moved first, the most recent first, then the others in the order of the project list, with zeros the node meant', () => {
    const projects = [projectOf('app', 'app#1', 'next'), projectOf('app', 'app#2'), projectOf('app', 'app#3'), projectOf('web', 'web#1')]
    const rows = progressRows(projects, answerOf([
      listed('app', 'app#3', [0, 2, 0, 0, 0], ago(7200)),
      listed('web', 'web#1', [1, 0, 0, 0, 1], ago(60)),
    ]))
    expect(rows.map((row) => row.key)).toEqual(['web/web#1', 'app/app#3', 'app/app#2', 'app/app#1'])
    expect(rows[0]).toMatchObject({ ref: 'web#1', title: 'web#1 title', isRead: true, sinceSeconds: 60, isStalled: false })
    expect(rows[2]).toMatchObject({ isRead: true, sinceSeconds: undefined, isStalled: true })
  })

  it('join a project of the answer to the one of the same team and reference only', () => {
    const rows = progressRows([projectOf('app', 'x#1')], answerOf([listed('web', 'x#1', [1, 0, 0, 0, 0], ago(60))]))
    expect(rows[0]?.sinceSeconds).toBeUndefined()
  })

  it('say a project stalled from the stall hours on, not a second before', () => {
    const at = (seconds: number) => progressRows([projectOf('app', 'app#1')], answerOf([listed('app', 'app#1', [0, 0, 1, 0, 0], ago(seconds))]))[0]
    expect(at(STALLED_HOURS * 3600 - 1)?.isStalled).toBe(false)
    expect(at(STALLED_HOURS * 3600)?.isStalled).toBe(true)
  })

  it('draw no count for a team whose progress was not read, and never call it stalled', () => {
    const rows = progressRows([projectOf('site', 'site#1')], answerOf([], [{ team: 'site', reason: 'the team node did not answer' }]))
    expect(rows[0]).toMatchObject({ isRead: false, sinceSeconds: undefined, isStalled: false })
  })

  it('count each open pull request of the project and its tasks once', () => {
    const project = projectOf('app', 'app#1', 'inProgress', [child('app#2', [41, 42]), child('app#3', [42])], [40])
    expect(progressRows([project], answerOf([]))[0]?.waiting).toBe(3)
  })
})

const row = (byWindow: number[] | undefined, isStalled = false): ProgressRow => {
  const done = (byWindow ?? []).reduce((sum, one) => sum + one, 0)
  return { key: 'k', team: 'app', ref: 'r', title: 't', priority: undefined, isRead: byWindow !== undefined, sinceSeconds: undefined, isStalled, waiting: 0, bar: { whole: done + 1, done, byWindow, before: 0 } }
}

describe('the tasks of a project as one bar', () => {
  it('give the done tasks of each window, then the ones before the windows, and leave the rest', () => {
    expect(taskBarOf({ done: 9, total: 14 }, [1, 0, 2, 0, 0])).toEqual({ whole: 14, done: 9, byWindow: [1, 0, 2, 0, 0], before: 6 })
    expect(taskBarOf({ done: 4, total: 4 }, NONE)).toEqual({ whole: 4, done: 4, byWindow: NONE, before: 4 })
  })

  it('hold the counts to the tasks that are done from the most recent window back, since the two answers are read at different times', () => {
    expect(taskBarOf({ done: 3, total: 5 }, [2, 0, 4, 1, 0])).toEqual({ whole: 5, done: 3, byWindow: [2, 0, 1, 0, 0], before: 0 })
  })

  it('draw the done tasks as one part when the node gave no split', () => {
    expect(taskBarOf({ done: 3, total: 5 }, undefined)).toEqual({ whole: 5, done: 3, byWindow: undefined, before: 3 })
  })
})

describe('a pick on the bars', () => {
  it('keeps the rows with tasks done in the picked window, or the stalled ones, and keeps everything when nothing is picked', () => {
    expect(isInPicked(row([0, 1, 0, 0, 0]), { kind: 'window', index: 1 })).toBe(true)
    expect(isInPicked(row([1, 0, 0, 0, 0]), { kind: 'window', index: 1 })).toBe(false)
    expect(isInPicked(row(undefined), { kind: 'window', index: 1 })).toBe(false)
    expect(isInPicked(row([1, 0, 0, 0, 0], true), { kind: 'stalled' })).toBe(true)
    expect(isInPicked(row([1, 0, 0, 0, 0], false), { kind: 'stalled' })).toBe(false)
    expect(isInPicked(row(undefined), undefined)).toBe(true)
  })

  it('adds up a window over the rows that have a split', () => {
    expect(windowSum([row([0, 2, 0, 0, 0]), row([0, 3, 1, 0, 0]), row([1, 0, 0, 0, 0]), row(undefined)], 1)).toEqual({ tasks: 5, projects: 2 })
  })
})

describe('the windows', () => {
  it('are spans from the end of the one before', () => {
    expect(spansOf([1, 3, 5, 12, 24])).toEqual([[0, 1], [1, 3], [3, 5], [5, 12], [12, 24]])
  })
})
