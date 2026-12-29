import { daysUntil, holdTimes } from './times'

const on = (day: number, hour = 16, minute = 20): Date => new Date(2026, 10, day, hour, minute)
const offered = (now: Date) => holdTimes(now).map(({ choice, at }) => [choice, at === undefined ? undefined : [at.getDate(), at.getHours(), at.getMinutes()]])

describe('the times a request can be put off until', () => {
  it('are in three hours, tomorrow morning, Monday morning and none, on a Tuesday', () => {
    expect(offered(on(24))).toEqual([
      ['hours', [24, 19, 20]],
      ['tomorrow', [25, 9, 0]],
      ['monday', [30, 9, 0]],
      ['open', undefined],
    ])
  })

  it('name the Monday of the next week on a Monday, however early', () => {
    expect(offered(on(23, 1))[2]).toEqual(['monday', [30, 9, 0]])
  })

  it('offer Monday morning once on a Sunday, as the next morning', () => {
    expect(offered(on(29)).map(([choice]) => choice)).toEqual(['hours', 'tomorrow', 'open'])
  })

  it('go over the end of a month and of a day', () => {
    expect(holdTimes(on(30, 23))[0]?.at).toEqual(new Date(2026, 11, 1, 2, 20))
    expect(holdTimes(on(30, 23))[1]?.at).toEqual(new Date(2026, 11, 1, 9))
  })
})

it('counts days by the calendar and not by hours', () => {
  expect(daysUntil(on(25, 0, 1), on(24, 23, 59))).toBe(1)
  expect(daysUntil(on(24, 23, 59), on(24, 0, 1))).toBe(0)
  expect(daysUntil(on(30), on(24))).toBe(6)
})
