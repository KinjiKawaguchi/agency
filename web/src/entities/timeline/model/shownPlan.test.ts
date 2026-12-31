import type { AgentTimeline, RunOutcome, Step, StepState } from '@/api/calls/timelines'
import { shownPlan, type Fold, type ShownStep } from './shownPlan'

const NOW = '2026-11-24T12:00:00Z'
const at = (time: string): string => `2026-11-24T${time}:00Z`
const MINUTE = 60_000

const step = (id: string, state: StepState, over: Partial<Step> = {}): Step => ({ id, title: id, state, isWithheld: false, changedAt: at('11:00'), isUnchanged: false, spans: [], steps: [], ...over })
const agent = (over: Partial<AgentTimeline>): AgentTimeline => ({ name: 'builder', steps: [], runs: [], requests: [], isUnreadable: false, ...over })
const rows = (steps: Step[]): ShownStep[] => shownPlan(agent({ steps }), NOW).rows as ShownStep[]
const done = (id: string): Step => step(id, 'done', { spans: [{ state: 'doing', from: at('10:00'), to: at('10:05') }] })

describe('the times of a step, worked out against the time of the answer', () => {
  it('counts a step being done from when it began to the answer', () => {
    const [one] = rows([step('a', 'doing', { spans: [{ state: 'doing', from: at('11:20') }] })])
    expect([one?.ms, one?.begunAt, one?.endedAt, one?.heldMs]).toEqual([40 * MINUTE, at('11:20'), undefined, undefined])
  })

  it('counts a done step from its first time to its last', () => {
    const spans = [{ state: 'doing' as const, from: at('10:00'), to: at('10:05') }, { state: 'doing' as const, from: at('10:30'), to: at('10:40') }]
    const [one] = rows([step('a', 'done', { spans })])
    expect([one?.ms, one?.endedAt]).toEqual([40 * MINUTE, at('10:40')])
  })

  it('says how long a waiting step has waited, from the wait that has not ended', () => {
    const spans = [{ state: 'waiting' as const, from: at('10:00'), to: at('10:10') }, { state: 'waiting' as const, from: at('11:30') }]
    const [one] = rows([step('a', 'waiting', { spans, changedAt: at('11:50') })])
    expect([one?.kind, one?.heldMs]).toEqual(['waiting', 30 * MINUTE])
  })

  it('counts a waiting step with no wait still going from its last change', () => {
    const spans = [{ state: 'waiting' as const, from: at('10:00'), to: at('10:10') }]
    const [one] = rows([step('a', 'waiting', { spans, changedAt: at('11:50') })])
    expect(one?.heldMs).toBe(10 * MINUTE)
  })

  it('calls a doing step the node finds unchanged so, and keeps its line', () => {
    const [one] = rows([step('a', 'doing', { isUnchanged: true, line: 'reading', changedAt: at('11:15') })])
    expect([one?.kind, one?.line, one?.heldMs]).toEqual(['unchanged', 'reading', 45 * MINUTE])
  })

  it('counts a pause from the last change', () => {
    expect(rows([step('a', 'paused', { changedAt: at('11:55') })])[0]?.heldMs).toBe(5 * MINUTE)
  })

  it('gives a step made of steps no time of its own until it is over, and no line or wait', () => {
    const parts = [step('b', 'doing', { spans: [{ state: 'doing', from: at('11:00') }] })]
    const [one] = rows([step('a', 'waiting', { line: 'x', spans: [{ state: 'doing', from: at('11:00') }], steps: parts })])
    expect([one?.ms, one?.line, one?.heldMs]).toEqual([undefined, undefined, undefined])
  })

  it('has no time for a step that has not begun', () => {
    const [one] = rows([step('a', 'todo')])
    expect([one?.ms, one?.begunAt]).toEqual([undefined, undefined])
  })
})

describe('what of a plan is on the screen', () => {
  it('leaves out a step given up before it began, and keeps one with time spent on it', () => {
    const spent = step('b', 'dropped', { spans: [{ state: 'doing', from: at('10:00'), to: at('10:40') }] })
    const plan = shownPlan(agent({ steps: [step('a', 'dropped'), spent, step('c', 'todo')] }), NOW)
    expect(plan.rows.map((row) => row.id)).toEqual(['b', 'c'])
    expect(plan.progress).toEqual({ done: 0, total: 1 })
  })

  it.each([
    [['a', 'b', 'c'], false, ['a', 'b', 'c', 'z']],
    [['a', 'b', 'c', 'd'], false, ['fold:a', 'd', 'z']],
  ])('folds four or more done steps at the head, all but the last: %j', (ids, _isFolded, shown) => {
    expect(rows([...ids.map(done), step('z', 'todo')]).map((row) => row.id)).toEqual(shown)
  })

  it('folds a list of only done steps from four', () => {
    expect(rows(['a', 'b', 'c'].map(done))).toHaveLength(3)
    expect(rows(['a', 'b', 'c', 'd'].map(done)).map((row) => row.id)).toEqual(['fold:a', 'd'])
  })

  it('counts the folded steps in the progress', () => {
    const plan = shownPlan(agent({ steps: [...['a', 'b', 'c', 'd'].map(done), step('z', 'todo')] }), NOW)
    expect((plan.rows[0] as unknown as Fold).steps).toHaveLength(3)
    expect(plan.progress).toEqual({ done: 4, total: 5 })
  })

  it('puts a run and an open request on their step, at any depth', () => {
    const plan = shownPlan(
      agent({
        steps: [step('a', 'doing', { steps: [step('b', 'doing')] })],
        runs: [{ id: 'r1', text: 'tests', step: 'b', from: at('11:50') }, { id: 'r2', step: 'b', from: at('11:00'), to: at('11:03') }],
        requests: [{ id: 'r-9', step: 'b' }],
      }),
      NOW,
    )
    const inner = (plan.rows[0] as ShownStep).steps[0] as ShownStep
    expect(inner.runs).toEqual([{ id: 'r1', text: 'tests', kind: 'doing', ms: 10 * MINUTE }, { id: 'r2', kind: 'ended', ms: 3 * MINUTE }])
    expect(inner.requests).toEqual(['r-9'])
    expect([plan.underWay, plan.ended]).toEqual([[], []])
  })

  it('keeps a run of no step on the screen apart', () => {
    const plan = shownPlan(agent({ steps: [step('a', 'dropped')], runs: [{ id: 'r1', from: at('11:59') }, { id: 'r2', step: 'a', from: at('11:58') }] }), NOW)
    expect(plan.underWay.map((row) => row.id)).toEqual(['r1', 'r2'])
  })

  it('parts the runs of no step that go on from those that are over, each the newest first', () => {
    const runs = [
      { id: 'long', from: at('08:00'), to: at('11:30') },
      { id: 'on-1', from: at('09:00') },
      { id: 'short', from: at('10:00'), to: at('10:05') },
      { id: 'on-2', from: at('11:00') },
    ]
    const plan = shownPlan(agent({ runs }), NOW)
    expect(plan.underWay.map((row) => row.id)).toEqual(['on-2', 'on-1'])
    expect(plan.ended.map((row) => row.id)).toEqual(['long', 'short'])
  })

  it('takes runs that ended together, as those of a session do, the last begun first, and those begun together as the node gave them last', () => {
    const runs = [
      { id: 'late', from: at('10:30'), to: at('11:00') },
      { id: 'a', from: at('10:00'), to: at('11:00') },
      { id: 'b', from: at('10:00'), to: at('11:00') },
    ]
    expect(shownPlan(agent({ runs }), NOW).ended.map((row) => row.id)).toEqual(['late', 'b', 'a'])
  })

  it('says of a run of a step whether it failed or was stopped', () => {
    const run = (id: string, outcome?: RunOutcome) => ({ id, step: 'a', from: at('11:00'), to: at('11:03'), ...(outcome === undefined ? {} : { outcome }) })
    const plan = shownPlan(agent({ steps: [step('a', 'doing')], runs: [run('r1', 'failed'), run('r2', 'stopped'), run('r3', 'succeeded'), run('r4')] }), NOW)
    expect((plan.rows[0] as ShownStep).runs.map(({ kind }) => kind)).toEqual(['failed', 'stopped', 'ended', 'ended'])
  })

  it('leaves a run that is over on its step', () => {
    const plan = shownPlan(agent({ steps: [step('a', 'doing')], runs: [{ id: 'r1', step: 'a', from: at('11:00'), to: at('11:03') }] }), NOW)
    expect((plan.rows[0] as ShownStep).runs.map((run) => run.id)).toEqual(['r1'])
    expect(plan.ended).toEqual([])
  })
})

describe('runs of no step with the same title', () => {
  const over = (id: string, text: string | undefined, from: string, to: string) => ({ id, ...(text === undefined ? {} : { text }), from: at(from), to: at(to) })

  it('are one row when they follow one another, with the time of the newest and the row’s name from the oldest', () => {
    const plan = shownPlan(agent({ runs: [over('r1', 'tests', '10:00', '10:05'), over('r2', 'tests', '10:10', '10:12'), over('r3', 'tests', '10:20', '10:21')] }), NOW)
    expect(plan.ended).toEqual([
      {
        id: 'r1',
        kind: 'ended',
        title: 'tests',
        ms: MINUTE,
        runs: [
          { id: 'r3', begunAt: at('10:20'), endedAt: at('10:21') },
          { id: 'r2', begunAt: at('10:10'), endedAt: at('10:12') },
          { id: 'r1', begunAt: at('10:00'), endedAt: at('10:05') },
        ],
      },
    ])
  })

  it('are rows of their own with another between them', () => {
    const plan = shownPlan(agent({ runs: [over('r1', 'tests', '10:00', '10:05'), over('r2', 'build', '10:10', '10:12'), over('r3', 'tests', '10:20', '10:21')] }), NOW)
    expect(plan.ended.map((row) => row.id)).toEqual(['r3', 'r2', 'r1'])
  })

  it('are not joined with those that are over while they go on, and are joined with one another', () => {
    const plan = shownPlan(agent({ runs: [over('r1', 'tests', '10:00', '10:05'), { id: 'r2', text: 'tests', from: at('11:00') }, { id: 'r3', text: 'tests', from: at('11:30') }] }), NOW)
    expect(plan.underWay.map(({ id, ms, runs }) => [id, ms, runs.length])).toEqual([['r2', 30 * MINUTE, 2]])
    expect(plan.ended.map(({ id, runs }) => [id, runs.length])).toEqual([['r1', 1]])
  })

  it('are one row only when they stand the same, and one that went well stands as one of which nothing is told', () => {
    const told = (id: string, from: string, outcome?: RunOutcome) => ({ ...over(id, 'tests', from, `${from.slice(0, 3)}59`), ...(outcome === undefined ? {} : { outcome }) })
    const runs = [told('r1', '05:00'), told('r2', '06:00', 'succeeded'), told('r3', '07:00', 'failed'), told('r4', '08:00', 'failed'), told('r5', '09:00', 'stopped'), told('r6', '10:00', 'succeeded')]
    expect(shownPlan(agent({ runs }), NOW).ended.map(({ id, kind, runs: all }) => [id, kind, all.length])).toEqual([['r6', 'ended', 1], ['r5', 'stopped', 1], ['r3', 'failed', 2], ['r1', 'ended', 2]])
  })

  it('are never one row where the answer gives no title', () => {
    const plan = shownPlan(agent({ runs: [over('r1', undefined, '10:00', '10:05'), over('r2', undefined, '10:10', '10:12')] }), NOW)
    expect(plan.ended.map(({ id, title }) => [id, title])).toEqual([['r2', undefined], ['r1', undefined]])
  })
})
