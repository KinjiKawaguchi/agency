import type { KpiInfo } from '@/api/outcomesApi'
import { axisOf, monthsBetween, nearestTo, shareOf, ticksOf } from './trendModel'

const UNITS = { minute: 'm', hour: 'h', day: 'd' }
const kpi = (unit: KpiInfo['unit']): KpiInfo => ({ id: 'k', label: 'K', kind: 'business', unit })

describe('ticksOf', () => {
  it.each([
    [41.5, 50, [40, 45, 50]],
    [1_350_000, 5_000_000, [1_000_000, 2_000_000, 3_000_000, 4_000_000, 5_000_000]],
    [-3, 2, [-4, -2, 0, 2]],
    [0.1, 0.3, [0.1, 0.15, 0.2, 0.25, 0.3]],
  ])('goes in round steps from under %d to over %d', (smallest, largest, ticks) => {
    expect(ticksOf(smallest, largest)).toEqual(ticks)
  })

  it('has two ticks at least for one number alone, and none under 0 for a 0', () => {
    expect(ticksOf(1_350_000, 1_350_000)).toEqual([1_000_000, 1_500_000])
    expect(ticksOf(10, 10)).toEqual([5, 10, 15])
    expect(ticksOf(0, 0)).toEqual([0, 0.5])
  })

  it('holds every number between its first and its last tick, in six steps at most', () => {
    const numbers = [-98_765, -12.5, -0.3, 0, 0.004, 0.7, 1, 3, 9.99, 10, 47, 1234.5, 5_000_000, 987_654_321]
    for (const smallest of numbers) {
      for (const largest of numbers.filter((one) => one >= smallest)) {
        const ticks = ticksOf(smallest, largest)
        expect(ticks[0]).toBeLessThanOrEqual(smallest)
        expect(ticks.at(-1)).toBeGreaterThanOrEqual(largest)
        expect(ticks.length).toBeGreaterThanOrEqual(2)
        expect(ticks.length).toBeLessThanOrEqual(7)
      }
    }
  })
})

describe('axisOf', () => {
  it('writes a duration in one unit, with round numbers of it', () => {
    const { ticks, format } = axisOf([3600, 5 * 3600], kpi('seconds'), 'en', UNITS)
    expect(ticks.map(format)).toEqual(['1h', '2h', '3h', '4h', '5h'])
  })

  it('has whole ticks for what is counted whole, and halves where a number has them', () => {
    const labels = (values: number[]) => {
      const { ticks, format } = axisOf(values, kpi('count'), 'en', UNITS)
      return ticks.map(format)
    }
    expect(labels([0, 2])).toEqual(['0', '1', '2'])
    expect(labels([0, 1.5])).toEqual(['0', '0.5', '1', '1.5'])
  })

  it('writes no two ticks of a percent that hardly moves as the same number', () => {
    const { ticks, format } = axisOf([41.5, 41.501], kpi('percent'), 'en', UNITS)
    expect(ticks.map(format)).toEqual(['41.5%', '41.51%'])
  })
})

describe('the days under a course', () => {
  it('stand where they are between the first and the last, and a single one at the end', () => {
    expect(['2026-11-20', '2026-11-21', '2026-11-24'].map((date) => shareOf(date, '2026-11-20', '2026-11-24'))).toEqual([0, 25, 100])
    expect(shareOf('2026-11-20', '2026-11-20', '2026-11-20')).toBe(100)
  })

  it('name the months that begin on the way, over the end of a year too', () => {
    expect(monthsBetween('2026-11-20', '2027-01-01')).toEqual(['2026-12-01', '2027-01-01'])
    expect(monthsBetween('2026-11-01', '2026-11-30')).toEqual([])
  })

  it('are pointed at by the nearest', () => {
    expect([0, 12, 13, 60, 100].map((share) => nearestTo(share, [0, 25, 100]))).toEqual([0, 0, 1, 1, 2])
  })
})
