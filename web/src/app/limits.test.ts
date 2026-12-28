import type { Funding } from '../api/clientApi'
import { inOrder } from './limits'

const NOW = Date.parse('2026-01-10T00:00:00Z')
const LATER = '2026-01-12T00:00:00Z'
const plan = (id: string, utilization: number, more: Partial<Funding['windows'][number]> = {}): Funding => ({
  id,
  label: id,
  kind: 'subscription',
  windows: [{ name: 'sevenDay', lengthHours: 168, utilization, resetsAt: LATER, ...more }],
})
const runsOut = { forecast: { projectedAtReset: 120, status: 'willRunOut', fullAt: '2026-01-11T00:00:00Z' } } as const
const ids = (sources: readonly Funding[]) => {
  const { first, rest } = inOrder(sources, NOW)
  return [first.map((one) => one.id), rest.map((one) => one.id)]
}

describe('which subscriptions are seen first', () => {
  it('are the ones that run out, then the most used, two at first', () => {
    expect(ids([plan('low', 3), plan('high', 90), plan('short', 40, runsOut), plan('mid', 50)])).toEqual([['short', 'high'], ['mid', 'low']])
  })

  it('are all that run out, however many those are', () => {
    expect(ids([plan('a', 40, runsOut), plan('b', 100), plan('c', 60, runsOut), plan('d', 99)])).toEqual([['b', 'c', 'a'], ['d']])
  })

  it('are not ordered by a reading from before its reset, and one that could not be read comes last', () => {
    const past = plan('past', 100, { resetsAt: '2026-01-09T00:00:00Z' })
    expect(ids([past, { ...plan('none', 0), windows: [] }, plan('zero', 0), plan('one', 1)])).toEqual([['one', 'zero'], ['past', 'none']])
  })
})
