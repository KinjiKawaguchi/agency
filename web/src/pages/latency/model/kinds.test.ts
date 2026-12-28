import { BUCKET_COUNT, type LatencySeries } from '@/api/metricsApi'
import { CALL_LIMIT_MS, CLIENT_LIMIT_MS, kindsOf, tallyOf } from './kinds'

/** `count` durations in the bucket at `index`: 5 is 50 ms, 6 is 100 ms, 7 is 250 ms, 9 is 1 s, 10 is 2.5 s. */
const series = (kind: LatencySeries['kind'], group: string, index: number, count: number, more: Partial<LatencySeries> = {}): LatencySeries => ({
  kind,
  name: `${kind} ${group}`,
  status: '2xx',
  group,
  isInNodeRead: false,
  count,
  errors: 0,
  sumMs: 0,
  buckets: Array.from({ length: BUCKET_COUNT }, (_, at) => (at === index ? count : 0)),
  byHour: [],
  ...more,
})
const read = (group: string, index: number, count: number) => series('serve', group, index, count, { isInNodeRead: true })
const idsOf = (all: readonly LatencySeries[], budget?: number) => kindsOf({ series: [...all], ...(budget === undefined ? {} : { budgetInNodeReadP95Ms: budget }) }).map((kind) => kind.id)

describe('what is compared with one another', () => {
  it('holds only the in-node reads to the node’s limit, and no other answer of the node to any', () => {
    const [reads, answers] = kindsOf({ series: [read('teams', 7, 10), series('serve', 'teams', 9, 10)], budgetInNodeReadP95Ms: 100 })
    expect([reads?.id, reads?.limitMs, reads?.groups[0]?.verdict]).toEqual(['reads', 100, 'over'])
    expect([answers?.id, answers?.limitMs, answers?.groups[0]?.verdict]).toEqual(['answers', undefined, undefined])
    expect(reads?.groups[0]?.count).toBe(10)
  })

  it('judges nothing of the reads when the node names no limit', () => {
    expect(kindsOf({ series: [read('teams', 7, 10)] })[0]?.groups[0]?.verdict).toBeUndefined()
  })

  it('holds what a client waited for, and what the node’s calls took, to their own limits', () => {
    const kinds = kindsOf({ series: [series('client', 'desk', 8, 1, { client: 'web' }), series('client', 'desk', 9, 1, { client: 'ios' }), series('call', 'runtime', 9, 1), series('call', 'peer', 10, 1)] })
    expect(kinds.map((kind) => [kind.id, kind.limitMs, ...kind.groups.map((group) => group.verdict)])).toEqual([
      ['web', CLIENT_LIMIT_MS, 'within'],
      ['ios', CLIENT_LIMIT_MS, 'over'],
      ['calls', CALL_LIMIT_MS, 'over', 'within'],
    ])
  })

  it('names a client it does not know as another one, and leaves out a kind nothing was measured of', () => {
    expect(idsOf([series('client', 'desk', 5, 1, { client: 'tablet' }), series('call', 'peer', 5, 0)])).toEqual(['otherClient'])
    expect(idsOf([])).toEqual([])
  })

  it('puts what is past its limit first, and the busiest first among the rest', () => {
    const [reads] = kindsOf({ series: [read('desk', 5, 100), read('usage', 5, 200), read('teams', 7, 1)], budgetInNodeReadP95Ms: 100 })
    expect(reads?.groups.map((group) => group.key)).toEqual(['teams', 'usage', 'desk'])
  })

  it('gives a group the series of its own kind alone, for its hours', () => {
    const [reads] = kindsOf({ series: [read('teams', 5, 1), series('serve', 'teams', 9, 1), read('desk', 5, 1)], budgetInNodeReadP95Ms: 100 })
    expect(reads?.groups.find((group) => group.key === 'teams')?.series).toHaveLength(1)
  })

  it('counts the groups that are over and those that cannot be told, of those that have a limit', () => {
    const kinds = kindsOf({ series: [read('teams', 7, 1), read('desk', 9, 1), read('usage', 5, 1), series('serve', 'teams', 9, 1)], budgetInNodeReadP95Ms: 175 })
    expect(tallyOf(kinds)).toEqual({ judged: 3, over: 1, undetermined: 1 })
  })
})

describe('a call that is slower than its group', () => {
  const busy = (index: number) => read('teams', index, 1000)
  const rare = (index: number, name = 'GET /rare') => ({ ...read('teams', index, 10), name })
  const markOf = (limit: number | undefined, ...all: LatencySeries[]) => {
    const kinds = kindsOf({ series: all, ...(limit === undefined ? {} : { budgetInNodeReadP95Ms: limit }) })
    return { group: kinds[0]?.groups[0]?.verdict, mark: kinds[0]?.groups[0]?.mark, tally: tallyOf(kinds) }
  }

  it('marks its group, which is within the limit itself, and is counted', () => {
    expect(markOf(100, busy(2), rare(9))).toEqual({ group: 'within', mark: { verdict: 'over', calls: 1 }, tally: { judged: 1, over: 1, undetermined: 0 } })
    expect(markOf(100, busy(2), rare(9), rare(10, 'GET /rarer')).mark).toEqual({ verdict: 'over', calls: 2 })
  })

  it('marks it as one nobody can tell of where the limit lies inside the call’s step', () => {
    expect(markOf(175, busy(2), rare(7))).toEqual({ group: 'within', mark: { verdict: 'undetermined', calls: 1 }, tally: { judged: 1, over: 0, undetermined: 1 } })
  })

  it('is told before what cannot be told of the group, and after the group’s own', () => {
    expect(markOf(175, busy(7), rare(9)).mark).toEqual({ verdict: 'over', calls: 1 })
    expect(markOf(175, busy(9), rare(10)).mark).toEqual({ verdict: 'over' })
    expect(markOf(175, busy(7), rare(2)).mark).toEqual({ verdict: 'undetermined' })
  })

  it('marks nothing where all calls are within, or where there is no limit', () => {
    expect(markOf(100, busy(2), rare(5)).mark).toBeUndefined()
    expect(markOf(undefined, busy(2), rare(9)).mark).toBeUndefined()
  })

  it('puts its group before the ones with nothing to tell', () => {
    const [reads] = kindsOf({ series: [read('desk', 2, 5000), busy(2), rare(9)], budgetInNodeReadP95Ms: 100 })
    expect(reads?.groups.map((group) => group.key)).toEqual(['teams', 'desk'])
  })
})
