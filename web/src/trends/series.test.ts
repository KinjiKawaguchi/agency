import { daysEnding, niceMax, pathOf, positionOf } from './series'

describe('the days of a period', () => {
  it('count back from the last one, across a month end', () => {
    expect(daysEnding('2026-12-02', 4)).toEqual(['2026-11-29', '2026-11-30', '2026-12-01', '2026-12-02'])
  })

  it('end at the day they are given, which may be a day ahead of the UTC date', () => {
    expect(daysEnding('2026-11-26', 3)).toEqual(['2026-11-24', '2026-11-25', '2026-11-26'])
  })
})

describe('axis tops', () => {
  it('rounds up to 1, 2, or 5 times a power of ten', () => {
    expect([0, 0.8, 1.2, 3, 7, 120, 5000].map(niceMax)).toEqual([1, 1, 2, 5, 10, 200, 5000])
  })
})

describe('where a day sits across the plot', () => {
  it('is 0 at the first day and 1 at the last, and in the middle for a single day', () => {
    expect([positionOf(0, 5), positionOf(2, 5), positionOf(4, 5), positionOf(0, 1)]).toEqual([0, 0.5, 1, 0.5])
  })
})

describe('the path of a line', () => {
  const values = [1, null, 2, null]

  it('breaks at a day that has no value', () => {
    expect(pathOf(values, 2)).toBe('M12.50 50.00M62.50 0.00')
  })

  it('goes on over such a day when it is joined', () => {
    expect(pathOf(values, 2, true)).toBe('M12.50 50.00L62.50 0.00')
    expect(pathOf([null, 2, null, 1], 2, true)).toBe('M37.50 0.00L87.50 50.00')
  })
})
