import { itemsOf } from '@/entities/task'
import type { TeamTickets } from '@/api/ticketsAnswers'
import { choicesOf, periodName, periodsOf } from './periodModel'

const launch = { id: 'm', title: 'Launch' }
const first = { id: 'i', title: 'First', start: '2026-12-01', end: '2026-12-07' }
const team = (name: string, extra: Partial<TeamTickets>): TeamTickets => ({
  org: 'acme', team: name, generatedAt: '2026-12-01T00:00:00Z', epics: [],
  withoutEpic: [{ ref: 'app#1', title: 'One', status: 'next', pullRequests: [] }],
  ...extra,
})
const reported = team('app', {
  milestones: [launch],
  iterations: [first],
  withoutEpic: [{ ref: 'app#1', title: 'One', status: 'next', milestone: 'm', iteration: 'i', pullRequests: [] }],
})

describe('grouping the tasks a unit lists', () => {
  it('uses the first reporting source of a task even if an earlier team gave no list, counting it once', () => {
    const teams = [team('older', {}), reported, { ...reported, team: 'second', milestones: [{ ...launch, title: 'Renamed' }] }]
    const { tasks } = itemsOf(teams, 'merged')
    expect(periodsOf(teams, 'milestones', tasks)).toEqual([{ period: launch, tasks }])
    expect(periodsOf(teams, 'iterations', tasks)).toEqual([{ period: first, tasks }])
  })

  it('keeps a missing list distinct from an empty one', () => {
    const absent = team('older', {})
    const empty = team('empty', { milestones: [] })
    expect(choicesOf([absent]).views).toEqual(['tree', 'board', 'projects', 'list'])
    expect(choicesOf([empty]).views).toEqual(['tree', 'board', 'projects', 'milestones', 'list'])
    expect(periodsOf([absent], 'milestones', itemsOf([absent]).tasks)).toEqual([])
    const { tasks } = itemsOf([empty])
    expect(periodsOf([empty], 'milestones', tasks)).toEqual([{ period: undefined, tasks }])
  })

  it('uses the service’s words where known, and the common word for mixed sources', () => {
    expect(periodName('iterations', 'linear')).toBe('cycles')
    expect(periodName('milestones', 'jira')).toBe('versions')
    expect(periodName('iterations', 'jira')).toBe('sprints')
    const mixed = choicesOf([{ ...reported, tracker: 'linear' }, { ...reported, team: 'web', tracker: 'github' }])
    expect(periodName('iterations', mixed.tracker)).toBe('iterations')
  })
})
