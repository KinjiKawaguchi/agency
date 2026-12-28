import sample from '../../../../../testdata/client/tickets.json' with { type: 'json' }
import type { OrgChart } from '@/api/clientApi'
import { readTickets } from '@/api/ticketsAnswers'
import { epicsOf, looseOf } from '../ui/tabs/tasks/order'
import { treeOf } from './unitModel'
import { teamsOfUnit } from './unitModel'
import { answerOfUnit, tasksOfUnit } from './unitTasks'

type ChartUnit = OrgChart['units'][number]
const chartOf = (units: ChartUnit[]): OrgChart => ({ org: 'acme', label: 'Acme', version: 1, shape: 2, units, members: [] })
const unit = (id: string, parent?: string, team = false): ChartUnit => ({
  id,
  label: id.toUpperCase(),
  ...(parent === undefined ? {} : { parent }),
  ...(team ? { team: { node: 'https://alice.example' } } : {}),
  holds: { people: 0, agents: 0 },
})

describe('the teams of a unit', () => {
  const tree = treeOf(chartOf([unit('top'), unit('dev', 'top'), unit('app', 'dev', true), unit('web', 'app', true), unit('ops', 'top', true), unit('lone', undefined, true)]))

  it('are the unit’s own and those of every unit under it, the unit first and then its children in the order of the definition', () => {
    expect(teamsOfUnit(tree, 'top')).toEqual(['app', 'web', 'ops'])
    expect(teamsOfUnit(tree, 'dev')).toEqual(['app', 'web'])
    expect(teamsOfUnit(tree, 'app')).toEqual(['app', 'web'])
    expect(teamsOfUnit(tree, 'web')).toEqual(['web'])
  })

  it('are none for a unit that no harness runs and that has no unit under it that one runs, and for a unit the chart does not have', () => {
    const bare = treeOf(chartOf([unit('a'), unit('b', 'a')]))
    expect(teamsOfUnit(bare, 'a')).toEqual([])
    expect(teamsOfUnit(tree, 'nowhere')).toEqual([])
  })

  it('are counted once on a chart whose units loop', () => {
    const loop = treeOf(chartOf([unit('p', 'q', true), unit('q', 'p', true)]))
    expect(teamsOfUnit(loop, 'p')).toEqual(['p', 'q'])
  })
})

describe('the tasks of a unit', () => {
  const answer = readTickets(sample)

  it('are the answers of its teams, as they answered, and no other team’s', () => {
    const none = tasksOfUnit(answer, ['elsewhere'])
    expect(none.teams).toEqual([])
    expect(none.hasTeam).toBe(true)
    expect(none.unavailable).toEqual([{ team: 'elsewhere', reason: undefined }])
    const own = tasksOfUnit(answer, ['app'])
    expect(own.teams.map((team) => team.team)).toEqual(['app'])
    expect(epicsOf(answerOfUnit(answer, own))).toEqual(epicsOf(answer))
    expect(looseOf(answerOfUnit(answer, own))).toEqual(looseOf(answer))
  })

  it('name a team of the unit that did not answer, with the reason the node gave', () => {
    const withMissing = { ...answer, unavailable: [{ team: 'web', reason: 'the team’s node did not answer' }] }
    const tasks = tasksOfUnit(withMissing, ['app', 'web'])
    expect(tasks.teams.map((team) => team.team)).toEqual(['app'])
    expect(tasks.unavailable).toEqual([{ team: 'web', reason: 'the team’s node did not answer' }])
  })

  it('keep the code the node gave next to a team’s reason, in the unit’s tasks and in the unit’s answer', () => {
    const withCode = { ...answer, unavailable: [{ team: 'web', reason: 'the team’s node did not answer', code: 'couldNotReach' as const }] }
    const tasks = tasksOfUnit(withCode, ['app', 'web'])
    expect(tasks.unavailable).toEqual([{ team: 'web', reason: 'the team’s node did not answer', code: 'couldNotReach' }])
    expect(answerOfUnit(withCode, tasks).unavailable).toEqual(withCode.unavailable)
  })

  it('name a team of the unit that neither list has, with no reason, and never leave it out: its tasks are not known, and not none', () => {
    const tasks = tasksOfUnit(answer, ['app', 'unnamed', 'web'])
    expect(tasks.teams.map((team) => team.team)).toEqual(['app'])
    expect(tasks.unavailable).toEqual([
      { team: 'unnamed', reason: undefined },
      { team: 'web', reason: undefined },
    ])
    const none = tasksOfUnit({ ...answer, teams: [], unavailable: [] }, ['app'])
    expect(none.teams).toEqual([])
    expect(none.unavailable).toEqual([{ team: 'app', reason: undefined }])
  })

  it('carry no code key for a reason the node gave without one, in the unit’s tasks and in the unit’s answer', () => {
    const noCode = { ...answer, unavailable: [{ team: 'web', reason: 'the team’s node did not answer' }] }
    const tasks = tasksOfUnit(noCode, ['app', 'web'])
    expect(tasks.unavailable).toStrictEqual([{ team: 'web', reason: 'the team’s node did not answer' }])
    expect(answerOfUnit(noCode, tasks).unavailable).toStrictEqual(noCode.unavailable)
  })

  it('leave a team with no reason out of the unit’s answer, which lists only what the node gave a reason for', () => {
    const given = { ...answer, unavailable: [{ team: 'web', reason: 'the team’s node did not answer' }] }
    const tasks = tasksOfUnit(given, ['app', 'unnamed', 'web'])
    expect(tasks.unavailable.map((one) => one.team)).toEqual(['unnamed', 'web'])
    expect(answerOfUnit(given, tasks).unavailable).toStrictEqual([{ team: 'web', reason: 'the team’s node did not answer' }])
  })

  it('say that a unit has no team at all, which is not an empty board', () => {
    expect(tasksOfUnit(answer, []).hasTeam).toBe(false)
  })
})
