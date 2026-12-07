import type { UsageWindow } from '../api/clientApi'
import { reachesAt } from './forecast'

const HOUR = 3_600_000
const NOW = Date.parse('2026-11-25T12:00:00Z')

type Forecast = NonNullable<UsageWindow['forecast']>

/** A five-hour window `elapsed` into its length, with the use so far and the forecast the node gave it, if any. */
const reading = (elapsed: number, utilization: number, forecast?: Forecast): UsageWindow => ({
  name: 'fiveHour',
  lengthHours: 5,
  utilization,
  resetsAt: new Date(NOW + 5 * HOUR - elapsed).toISOString(),
  ...(forecast === undefined ? {} : { forecast }),
})

const paced = (projectedAtReset: number): Forecast => ({ projectedAtReset, hasPace: true, status: 'onPace' })

describe('reachesAt', () => {
  it('is when the pace so far reaches a percent that comes before the reset', () => {
    // 50% took 2.5 hours of 5, so 80% comes at 4 hours: 1.5 hours from now.
    const at = reachesAt(reading(2.5 * HOUR, 50, paced(100)), 80, NOW)
    expect(Date.parse(at ?? '') - NOW).toBeCloseTo(1.5 * HOUR, -4)
  })

  it('is the reset itself when the projection ends exactly at the percent', () => {
    // 40% took 2.5 hours of 5: 80% at the reset.
    const at = reachesAt(reading(2.5 * HOUR, 40, paced(80)), 80, NOW)
    expect(Date.parse(at ?? '') - NOW).toBeCloseTo(2.5 * HOUR, -4)
  })

  it('is none when the node projects less than the percent for the reset', () => {
    expect(reachesAt(reading(2.5 * HOUR, 30, paced(60)), 80, NOW)).toBeUndefined()
  })

  it('is none when the percent is already reached', () => {
    expect(reachesAt(reading(2.5 * HOUR, 80, paced(160)), 80, NOW)).toBeUndefined()
    expect(reachesAt(reading(2.5 * HOUR, 90, paced(180)), 80, NOW)).toBeUndefined()
  })

  it('is none when the node says there is no pace, does not say, or gave no forecast', () => {
    expect(reachesAt(reading(HOUR / 10, 5, { projectedAtReset: 5, hasPace: false, status: 'onPace' }), 80, NOW)).toBeUndefined()
    expect(reachesAt(reading(2.5 * HOUR, 50, { projectedAtReset: 100, status: 'onPace' }), 80, NOW)).toBeUndefined()
    expect(reachesAt(reading(2.5 * HOUR, 50), 80, NOW)).toBeUndefined()
  })
})
