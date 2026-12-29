import { createFormatters } from '@/i18n/format'
import '@/i18n/areas/core'
import { saidAt } from './saidAt'

const now = new Date(2026, 0, 8, 10, 0).getTime()
const iso = (year: number, month: number, day: number, hour: number, minute = 0): string => new Date(year, month - 1, day, hour, minute).toISOString().replace(/\.\d+Z$/, 'Z')
const said = (at: string): string => saidAt(at, { fmt: createFormatters('en', () => now), locale: 'en' }, now).replace(/\s+/g, ' ')

describe('when an entry of a chat was written', () => {
  it('is the day in a word for today and yesterday, then the date, with its year in another year', () => {
    expect(said(iso(2026, 1, 8, 9, 12))).toBe('Today 9:12 AM')
    expect(said(iso(2026, 1, 7, 18, 20))).toBe('Yesterday 6:20 PM')
    expect(said(iso(2026, 1, 5, 15, 10))).toBe('Jan 5 3:10 PM')
    expect(said(iso(2025, 12, 22, 15, 10))).toBe('Dec 22, 2025 3:10 PM')
  })

  it('is said as not known where the time cannot be read', () => {
    expect(said('never')).not.toContain('never')
  })
})
