import type { HourPoint } from '../model/trend'
import { linesOf } from './HourTrend'

const hour = (ms?: number): HourPoint => ({ at: 0, count: ms === undefined ? 0 : 1, isExact: true, value: ms === undefined ? { kind: 'none' } : { kind: 'atMost', ms } })
const drawn = (...points: HourPoint[]) => linesOf(points, (ms) => 100 - ms, 100)

describe('the hours as they are drawn', () => {
  it('have a dot for an hour with none beside it: a path that only begins is not drawn', () => {
    expect(drawn(hour(), hour(50), hour())).toEqual({ line: '', dots: 'M1.5 50.00h0', area: '' })
  })

  it('have a line through hours that follow one another, and no dot for them', () => {
    const { line, dots, area } = drawn(hour(50), hour(20), hour(), hour(10))
    expect(line).toBe('M0.5 50.00L1.5 80.00')
    expect(dots).toBe('M3.5 90.00h0')
    expect(area).toBe('M0.5 50.00L1.5 80.00L1.5 100.00L0.5 100.00Z')
  })

  it('have nothing where there was no call', () => {
    expect(drawn(hour(), hour())).toEqual({ line: '', dots: '', area: '' })
  })
})
