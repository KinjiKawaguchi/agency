import { createFormatters } from './format'
import './areas/core'

// When a thing of a list happened, said as a person would say it: the time passed today, then the day.
const now = new Date(2026, 0, 8, 10, 0).getTime()
const iso = (year: number, month: number, day: number, hour: number, minute = 0): string => new Date(year, month - 1, day, hour, minute).toISOString().replace(/\.\d+Z$/, 'Z')
const fmt = createFormatters('en', () => now)
const said = (at: string): string => fmt.since(at, 'just now')

describe('when a thing of a list happened', () => {
  it('is the time passed, earlier today', () => {
    expect(said(iso(2026, 1, 8, 10))).toBe('just now')
    expect(said(iso(2026, 1, 8, 9, 55))).toBe('5 minutes ago')
    expect(said(iso(2026, 1, 8, 8))).toBe('2 hours ago')
  })

  it('is the minutes passed even across midnight', () => {
    const justAfter = createFormatters('en', () => new Date(2026, 0, 8, 0, 10).getTime())
    expect(justAfter.since(iso(2026, 1, 7, 23, 50), 'just now')).toBe('20 minutes ago')
  })

  it('is "Yesterday", then the day of the week, then the date, with its year in another year', () => {
    expect(said(iso(2026, 1, 7, 23))).toBe('Yesterday')
    expect(said(iso(2026, 1, 5, 9))).toBe('Monday')
    expect(said(iso(2026, 1, 1, 9))).toBe('Jan 1')
    expect(said(iso(2025, 12, 22, 9))).toBe('Dec 22, 2025')
  })
})
