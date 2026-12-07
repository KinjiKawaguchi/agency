import type { DayEvaluation } from '../api/evaluationApi'
import { allMerged, countMax, daysEnding, emptyCounts, fillDays, hasMergesWithoutCost, isCostKnown, median, niceMax, rollingCostPerPullRequest, rollingMedian, totalMerged } from './series'

const day = (date: string, overrides: Partial<DayEvaluation> = {}): DayEvaluation => ({ date, merged: emptyCounts(), reverts: 0, mainRedSeconds: 0, costUsd: 0, prLeadSeconds: [], issueLeadSeconds: [], ...overrides })

describe('fillDays', () => {
  it('lists every day of the period, oldest first, with the days the node left out empty', () => {
    const rows = fillDays([day('2026-11-23', { reverts: 1 }), day('2026-11-26', { reverts: 2 })], 5, '2026-11-26')
    expect(rows.map((row) => row.date)).toEqual(['2026-11-22', '2026-11-23', '2026-11-24', '2026-11-25', '2026-11-26'])
    expect(rows.map((row) => row.reverts)).toEqual([0, 1, 0, 0, 2])
  })

  it('crosses a month and a year end', () => {
    expect(fillDays([], 3, '2027-01-01').map((row) => row.date)).toEqual(['2026-12-30', '2026-12-31', '2027-01-01'])
  })
})

describe('a team whose usage is not known', () => {
  const withoutCost = (date: string, overrides: Partial<DayEvaluation> = {}): DayEvaluation => {
    const { costUsd: _cost, ...rest } = day(date, overrides)
    return rest
  }

  it('is known when a day has its cost, and not when no day has one', () => {
    expect(isCostKnown([day('a', { costUsd: 0 })])).toBe(true)
    expect(isCostKnown([withoutCost('a'), day('b', { costUsd: 3 })])).toBe(true)
    expect(isCostKnown([withoutCost('a'), withoutCost('b')])).toBe(false)
    expect(isCostKnown([])).toBe(false)
  })

  it('fills a day the node left out with a cost of 0 for a team that has costs, and with none for one that has none', () => {
    const known = fillDays([day('2026-11-23', { costUsd: 4 })], 3, '2026-11-24')
    expect(known.map((row) => row.costUsd)).toEqual([0, 4, 0])
    const unknown = fillDays([withoutCost('2026-11-23', { reverts: 1 })], 3, '2026-11-24')
    expect(unknown.map((row) => 'costUsd' in row)).toEqual([false, false, false])
  })

  it('has pull requests merged without a cost only where something merged on a day that has none', () => {
    const merged = { ...emptyCounts(), fix: 1 }
    expect(hasMergesWithoutCost([withoutCost('a', { merged }), day('b')])).toBe(true)
    expect(hasMergesWithoutCost([withoutCost('a', { reverts: 1 })])).toBe(true)
    expect(hasMergesWithoutCost([withoutCost('a'), withoutCost('b')])).toBe(false)
    expect(hasMergesWithoutCost([day('a', { costUsd: 0, merged })])).toBe(false)
  })

  it('has no cost per pull request in a window with a day that has no cost, though pull requests merged', () => {
    const merged = { ...emptyCounts(), feat: 2 }
    expect(rollingCostPerPullRequest([withoutCost('a', { merged }), withoutCost('b', { merged })], 2)).toEqual([null, null])
    expect(rollingCostPerPullRequest([day('a', { costUsd: 0, merged })], 1)).toEqual([0])
  })
})

describe('a team’s own period', () => {
  it('ends at the team’s last day, which may be a day ahead of the UTC date of the report, and keeps its newest day with all its numbers', () => {
    // 05:00 in Tokyo on the 26th is still the 25th in UTC; the node says the period ends on the 26th.
    const byDay = [day('2026-11-25', { reverts: 1 }), day('2026-11-26', { reverts: 2 })]
    const rows = fillDays(byDay, 3, '2026-11-26')
    expect(rows.map((row) => row.date)).toEqual(['2026-11-24', '2026-11-25', '2026-11-26'])
    expect(rows.reduce((sum, row) => sum + row.reverts, 0)).toBe(byDay.reduce((sum, row) => sum + row.reverts, 0))
  })

  it('counts the days back from the last one, across a month end', () => {
    expect(daysEnding('2026-12-02', 4)).toEqual(['2026-11-29', '2026-11-30', '2026-12-01', '2026-12-02'])
  })
})

describe('median', () => {
  it('is the middle value, the mean of the two middle ones, or nothing', () => {
    expect(median([5, 1, 3])).toBe(3)
    expect(median([4, 1, 3, 2])).toBe(2.5)
    expect(median([])).toBeNull()
  })
})

describe('rollingMedian', () => {
  const rows = [day('a', { prLeadSeconds: [10] }), day('b'), day('c', { prLeadSeconds: [30, 50] }), day('d'), day('e'), day('f', { prLeadSeconds: [90] })]

  it('pools every lead time of the days in the trailing window', () => {
    expect(rollingMedian(rows, (row) => row.prLeadSeconds, 3)).toEqual([10, 10, 30, 40, 40, 90])
  })

  it('says nothing while the window holds no lead time', () => {
    expect(rollingMedian([day('a'), day('b')], (row) => row.prLeadSeconds, 2)).toEqual([null, null])
  })
})

describe('rollingCostPerPullRequest', () => {
  it('divides the window’s cost by the window’s merged pull requests, and says nothing when none merged', () => {
    // Day b merged 2 features and a fix, and day c one revert, which the node counts on its own.
    const rows = [day('a', { costUsd: 10 }), day('b', { costUsd: 20, merged: { ...emptyCounts(), feat: 2, fix: 1 } }), day('c', { costUsd: 30, reverts: 1 })]
    const [first, second, third] = rollingCostPerPullRequest(rows, 2)
    expect(first).toBeNull()
    expect(second).toBe(10)
    expect(third).toBeCloseTo(50 / 4)
    expect(totalMerged(rows[1]!.merged)).toBe(3)
    expect(allMerged(rows[2]!)).toBe(1)
    expect(allMerged({ merged: { ...emptyCounts(), feat: 2 }, reverts: 1 })).toBe(3)
  })
})

describe('axis tops', () => {
  it('rounds up to 1, 2, or 5 times a power of ten', () => {
    expect([0, 0.8, 1.2, 3, 7, 120, 5000].map(niceMax)).toEqual([1, 1, 2, 5, 10, 200, 5000])
  })

  it('keeps counts whole in the middle of the axis too', () => {
    expect([0, 1, 2, 3, 5, 7, 11].map(countMax)).toEqual([2, 2, 2, 6, 6, 10, 20])
  })
})
