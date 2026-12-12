import { describe, expect, it } from 'vitest'
import { MalformedAnswer } from '../../../../api/malformedAnswer'
import { readProjectsProgress } from './projectsProgressAnswers'

const NONE = [0, 0, 0, 0, 0]

const project = { team: 'app', project: 'app#10', counts: [2, 0, 1, 0, 3], lastAt: '2026-11-24T11:40:00Z', doneIn24Hours: 2, doneCounts: [1, 0, 0, 0, 1] }
const { doneIn24Hours: _inDay, ...read } = project
const answer = { org: 'acme', generatedAt: '2026-11-24T12:00:00Z', windowHours: [1, 3, 5, 12, 24], projects: [project], unavailable: [{ team: 'site', reason: 'the team node did not answer' }] }
const withChange = (change: Record<string, unknown>) => ({ ...answer, ...change })
const withProject = (change: Record<string, unknown>) => withChange({ projects: [{ ...project, ...change }] })

describe('the answer of the progress of each project', () => {
  it('is read as the node gave it, and `cut` only when the node names a team', () => {
    expect(readProjectsProgress(answer)).toEqual({ ...answer, projects: [read] })
    expect(readProjectsProgress(withChange({ cut: ['app'] })).cut).toEqual(['app'])
    expect(readProjectsProgress(withChange({ projects: [] })).projects).toEqual([])
  })

  it('is read from a node of an earlier release, which gives no done tasks by window, as having none, not as 0', () => {
    const { doneCounts: _unused, ...older } = read
    const withSum = { ...older, doneIn24Hours: 2 }
    for (const given of [older, withSum]) {
      const projects = readProjectsProgress(withChange({ projects: [given] })).projects
      expect(projects).toEqual([{ ...older, doneCounts: undefined }])
      expect(projects[0]).not.toHaveProperty('doneCounts', NONE)
    }
  })

  it.each([
    ['a count for each window but one', withProject({ counts: [2, 0, 1, 0] }), 'progress counts'],
    ['a project listed with nothing in any window', withProject({ counts: [0, 0, 0, 0, 0] }), 'progress counts'],
    ['counts that are not a list', withProject({ counts: 6 }), 'progress counts'],
    ['a count below 0', withProject({ counts: [2, 0, -1, 0, 3] }), 'progress count'],
    ['a count that is not a whole number', withProject({ counts: [2, 0, 1.5, 0, 3] }), 'progress count'],
    ['a count that is not a number', withProject({ counts: [2, 0, '1', 0, 3] }), 'progress count'],
    ['a count above what ten reads of 500 hold', withProject({ counts: [5001, 0, 0, 0, 0] }), 'progress count'],
    ['a count of done tasks that is null', withProject({ doneIn24Hours: null }), 'progress done tasks'],
    ['a count of done tasks below 0', withProject({ doneIn24Hours: -1 }), 'progress done tasks'],
    ['a count of done tasks that is not a whole number', withProject({ doneIn24Hours: 1.5 }), 'progress done tasks'],
    ['a count of done tasks above what ten reads of 500 hold', withProject({ doneIn24Hours: 5001 }), 'progress done tasks'],
    ['done tasks by window that are not a list', withProject({ doneCounts: 2 }), 'progress done counts'],
    ['done tasks for each window but one', withProject({ doneCounts: [1, 0, 0, 1] }), 'progress done counts'],
    ['done tasks by window that do not add up to the day', withProject({ doneCounts: [1, 0, 0, 0, 2] }), 'progress done counts'],
    ['a count of done tasks in a window below 0', withProject({ doneCounts: [3, 0, 0, 0, -1] }), 'progress done count'],
    ['a count of done tasks in a window that is not a whole number', withProject({ doneCounts: [1.5, 0, 0, 0, 0.5] }), 'progress done count'],
    ['a count of done tasks in a window above what ten reads of 500 hold', withProject({ doneCounts: [5001, 0, 0, 0, 0], doneIn24Hours: 5000 }), 'progress done count'],
    ['a last move that is no time', withProject({ lastAt: 'yesterday' }), 'progress last move'],
    ['a project with no reference', withProject({ project: '' }), 'progress project'],
    ['a project of no team', withProject({ team: undefined }), 'progress team'],
    ['a project listed twice', withChange({ projects: [project, project] }), 'progress project twice'],
    ['projects that are not a list', withChange({ projects: project }), 'progress projects'],
    ['windows that do not rise', withChange({ windowHours: [1, 3, 3, 12, 24] }), 'progress windows'],
    ['a window of no hours', withChange({ windowHours: [0, 3, 5, 12, 24] }), 'progress windows'],
    ['no windows', withChange({ windowHours: [], projects: [] }), 'progress windows'],
    ['windows that are not a list', withChange({ windowHours: 24 }), 'progress windows'],
    ['a window longer than a week', withChange({ windowHours: [1, 3, 5, 12, 169], projects: [] }), 'progress window'],
    ['a team left out with no reason', withChange({ unavailable: [{ team: 'site' }] }), 'progress reason'],
    ['a team left out with no name', withChange({ unavailable: [{ reason: 'the team node did not answer' }] }), 'progress team'],
    ['teams left out that are not a list', withChange({ unavailable: {} }), 'progress unavailable'],
    ['a cut that is not a list', withChange({ cut: 'app' }), 'progress cut'],
    ['a cut team with no name', withChange({ cut: [''] }), 'progress cut team'],
    ['no time it was made', withChange({ generatedAt: undefined }), 'progress time'],
    ['no org', withChange({ org: undefined }), 'progress org'],
    ['no answer at all', null, 'progress windows'],
  ])('is refused with %s', (_what, given, bad) => {
    expect(() => readProjectsProgress(given)).toThrow(new MalformedAnswer(bad))
  })

  it('cuts the reason a team could not report, which its node wrote, at 200 characters', () => {
    const read = readProjectsProgress(withChange({ unavailable: [{ team: 'site', reason: `${'because '.repeat(60)}end` }] }))
    expect(read.unavailable).toEqual([{ team: 'site', reason: `${'because '.repeat(25).trimEnd()}…` }])
  })

  it('tells projects apart by their team and their reference together', () => {
    const projects = [project, { ...project, team: 'site' }, { ...project, project: 'app#11' }]
    expect(readProjectsProgress(withChange({ projects })).projects).toHaveLength(3)
  })

  it('accepts a project that moved in one window only, at the edge of what a window holds', () => {
    expect(readProjectsProgress(withProject({ counts: [0, 0, 0, 0, 5000] })).projects[0]?.counts).toEqual([0, 0, 0, 0, 5000])
  })
})
