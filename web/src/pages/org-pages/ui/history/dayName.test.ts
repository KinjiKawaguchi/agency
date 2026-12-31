import { createFormatters } from '@/i18n/format'
import { dayName } from './dayName'

const at = (year: number, month: number, day: number, hour = 12, minute = 0): number => new Date(year, month - 1, day, hour, minute).getTime()
const NOW = at(2026, 12, 29, 0, 10)
const name = (moment: number) => dayName(new Date(moment).toISOString(), { fmt: createFormatters('en', () => NOW), today: 'Today', yesterday: 'Yesterday' }, NOW)

describe('the heading over a day', () => {
  it('says today and yesterday by the midnights of the viewer’s clock, not by the hours that went by', () => {
    expect(name(at(2026, 12, 29, 0, 1))).toBe('Today')
    expect(name(at(2026, 12, 29, 23, 59))).toBe('Today')
    expect(name(at(2026, 12, 28, 23, 59))).toBe('Yesterday')
    expect(name(at(2026, 12, 28, 0, 0))).toBe('Yesterday')
    expect(name(at(2026, 12, 27, 23, 59))).toBe('Dec 27')
  })

  it('says a day of another year with its year, and one that is still to come by its date', () => {
    expect(name(at(2026, 1, 3))).toBe('Jan 3')
    expect(name(at(2025, 12, 31))).toBe('Dec 31, 2025')
    expect(name(at(2026, 12, 30))).toBe('Dec 30')
  })

  it('says a time that cannot be read as the formatters say it', () => {
    const fmt = createFormatters('en', () => NOW)
    expect(dayName('no time', { fmt, today: 'Today', yesterday: 'Yesterday' }, NOW)).toBe(fmt.dayWithYear('no time'))
  })
})
