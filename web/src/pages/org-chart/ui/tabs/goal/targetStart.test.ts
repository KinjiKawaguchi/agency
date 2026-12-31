import { startDayOf } from './targetStart'

describe('the day a new target’s deadline starts on', () => {
  it.each([
    [new Date(2026, 11, 28), '2027-03-31'],
    [new Date(2027, 0, 1), '2027-04-30'],
    [new Date(2027, 10, 30), '2028-02-29'],
    [new Date(2026, 8, 30, 23, 59), '2026-12-31'],
    [new Date(2026, 9, 1, 0, 0), '2027-01-31'],
  ])('is the last day of the month three months after %s', (now, day) => {
    expect(startDayOf(now)).toBe(day)
  })
})
