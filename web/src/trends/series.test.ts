import { daysEnding } from './series'

describe('the days of a period', () => {
  it('count back from the last one, across a month end', () => {
    expect(daysEnding('2026-12-02', 4)).toEqual(['2026-11-29', '2026-11-30', '2026-12-01', '2026-12-02'])
  })

  it('end at the day they are given, which may be a day ahead of the UTC date', () => {
    expect(daysEnding('2026-11-26', 3)).toEqual(['2026-11-24', '2026-11-25', '2026-11-26'])
  })
})
