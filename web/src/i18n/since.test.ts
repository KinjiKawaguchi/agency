import { createFormatters } from '@/i18n/format'
import '@/i18n/areas/core'
import { since } from './since'

// When the last thing of a chat was written, said as a person would say it: the time passed today, then the day.
const now = new Date(2026, 0, 8, 10, 0).getTime()
const iso = (year: number, month: number, day: number, hour: number, minute = 0): string => new Date(year, month - 1, day, hour, minute).toISOString().replace(/\.\d+Z$/, 'Z')
const saidAt = (moment: number) => (at: string): string => since(at, { fmt: createFormatters('en', () => moment), locale: 'en', justNow: 'just now', yesterday: 'Yesterday' }, moment)
const said = saidAt(now)

describe('when the last thing of a chat was written', () => {
  it('is the time passed, earlier today', () => {
    expect(said(iso(2026, 1, 8, 10))).toBe('just now')
    expect(said(iso(2026, 1, 8, 9, 55))).toBe('5 minutes ago')
    expect(said(iso(2026, 1, 8, 8))).toBe('2 hours ago')
  })

  it('is the minutes passed even across midnight', () => {
    expect(saidAt(new Date(2026, 0, 8, 0, 10).getTime())(iso(2026, 1, 7, 23, 50))).toBe('20 minutes ago')
  })

  it('is "Yesterday", then the day of the week, then the date, with its year in another year', () => {
    expect(said(iso(2026, 1, 7, 23))).toBe('Yesterday')
    expect(said(iso(2026, 1, 5, 9))).toBe('Monday')
    expect(said(iso(2026, 1, 1, 9))).toBe('Jan 1')
    expect(said(iso(2025, 12, 22, 9))).toBe('Dec 22, 2025')
  })

  it('is said as not known where the time cannot be read', () => {
    expect(said('never')).not.toContain('never')
  })
})
