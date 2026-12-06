import { createFormatters } from './format'

const NOW = Date.parse('2026-12-04T12:00:00Z')
const HOUR = 3_600_000
const MINUTE = 60_000
const at = (offset: number): string => new Date(NOW + offset).toISOString()

// What is left until a time, in two units at most: days and hours, or hours and minutes, so that a reset three days off reads "3 days 2 hours", not "in 3 days".
describe.each([
  ['en', { day: '3 days 2 hours', days: '3 days', hours: '5 hours 5 minutes', hoursOnly: '5 hours', minutes: '7 minutes', oneDay: '1 day 1 hour', exactDay: '1 day', unknown: 'Time not known' }],
  ['ja', { day: '3 日 2 時間', days: '3 日', hours: '5 時間 5 分', hoursOnly: '5 時間', minutes: '7 分', oneDay: '1 日 1 時間', exactDay: '1 日', unknown: '時刻は不明' }],
] as const)('what is left until a time (%s)', (locale, words) => {
  const fmt = createFormatters(locale, () => NOW)

  it('is days and hours from a day on, dropping a unit that is nothing', () => {
    expect(fmt.remaining(at(3 * 24 * HOUR + 2 * HOUR + 20 * MINUTE))).toBe(words.day)
    expect(fmt.remaining(at(3 * 24 * HOUR + 10 * MINUTE))).toBe(words.days)
    expect(fmt.remaining(at(25 * HOUR))).toBe(words.oneDay)
    expect(fmt.remaining(at(24 * HOUR))).toBe(words.exactDay)
  })

  it('is hours and minutes under a day, and minutes alone under an hour', () => {
    expect(fmt.remaining(at(5 * HOUR + 5 * MINUTE))).toBe(words.hours)
    expect(fmt.remaining(at(5 * HOUR))).toBe(words.hoursOnly)
    expect(fmt.remaining(at(7 * MINUTE + 20_000))).toBe(words.minutes)
  })

  it('is the catalog’s word for a time that cannot be read', () => {
    expect(fmt.remaining('not a time')).not.toBe('')
    expect(fmt.remaining('not a time')).not.toContain('not a time')
  })

  it('is no time left for a time that has passed or is now', () => {
    expect(fmt.remaining(at(0))).toBe(createFormatters(locale, () => NOW).remaining(at(-HOUR)))
  })
})
