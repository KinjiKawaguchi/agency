import { compareNewestFirst, instantOf } from './instant'
import { createFormatters } from './format'
import { time as enTime } from './en/shell'
import { time as jaTime } from './ja/shell'

// A time the node gave may be anything: a peer team's node sends it through the home node, so it is not ours to trust. Each formatter says the catalog's word for one it cannot read,
// never throws, and never draws the string it was given.

const now = Date.parse('2026-01-10T12:00:00Z')
const BIDI = `${String.fromCodePoint(0x202e)}evil${String.fromCodePoint(0x202c)}`
const BAD = ['', 'x', '9999999999999999', '2026-13-45T25:00:00Z', BIDI, '+275761-01-01T00:00:00Z', '<b>now</b>'] as const

describe.each([
  ['en', enTime.unknown],
  ['ja', jaTime.unknown],
] as const)('a time the node gave that cannot be read (%s)', (locale, word) => {
  const fmt = createFormatters(locale, () => now)

  it.each(BAD)('is the catalog’s word in every formatter of a time, and nothing throws: %j', (bad) => {
    for (const read of [fmt.relative(bad, 'now'), fmt.since(bad, 'now'), fmt.short(bad, 'now'), fmt.dateTime(bad), fmt.clock(bad), fmt.day(bad), fmt.shortDate(bad), fmt.calendarDate(bad)]) {
      expect(read).toBe(word)
      expect(read).not.toContain(bad === '' ? 'never' : bad)
    }
  })

  it('says it is not a time, and a time is one', () => {
    for (const bad of BAD) expect(fmt.isTime(bad)).toBe(false)
    expect(fmt.isTime('2026-01-10T09:00:00Z')).toBe(true)
      })

  it('leaves a time that can be read as it was, and a time in the far future as now', () => {
    expect(fmt.relative('2026-01-10T11:59:40Z', 'now')).toBe('now')
    expect(fmt.relative('2026-01-10T12:00:40Z', 'now')).toBe('now')
    expect(fmt.relative('2026-01-10T09:00:00Z', 'now')).not.toBe(word)
    expect(fmt.dateTime('2026-01-10T09:00:00Z')).not.toBe(word)
  })
})

// What `Date.parse` takes and the wire form (RFC 3339, UTC, `Z`) does not: not a time, as the desktop reads it.
const NOT_THE_FORM = ['1', '9999', 'Dec 31 9999', '2026-02-30T00:00:00Z', '2026-01-02 03:04', '2026-01-02T03:04:05+09:00', '2026-01-02T03:04:05', '2026-01-02T03:04:60Z', '2026-01-02T24:00:00Z', ' 2026-01-02T03:04:05Z', '2026-01-02T03:04:05Z ', '2026-01-02T03:04:05Zjunk', '2026-00-10T00:00:00Z', '2026-01-00T00:00:00Z', '2026-01-02T03:60:00Z'] as const

describe('what a time is', () => {
  it.each(NOT_THE_FORM)('is not a time: %j', (text) => {
    expect(instantOf(text)).toBeUndefined()
    for (const locale of ['en', 'ja'] as const) expect(createFormatters(locale, () => now).dateTime(text)).toBe(locale === 'en' ? enTime.unknown : jaTime.unknown)
  })

  it('is the wire form with a date that exists, with or without a fraction', () => {
    expect(instantOf('2026-01-10T09:00:00Z')).toBe(Date.parse('2026-01-10T09:00:00Z'))
    expect(instantOf('2026-01-10T09:00:00.123456Z')).toBe(Date.parse('2026-01-10T09:00:00.123Z'))
    expect(instantOf('2028-02-29T23:59:59Z')).toBe(Date.parse('2028-02-29T23:59:59Z'))
    expect(instantOf('2027-02-29T00:00:00Z')).toBeUndefined()
  })

  it('never sorts a string outside the form before a real time', () => {
    expect(compareNewestFirst('9999', '2026-12-03T00:00:00Z')).toBeGreaterThan(0)
    expect(['9999', '2026-12-03T00:00:00Z'].toSorted(compareNewestFirst)).toEqual(['2026-12-03T00:00:00Z', '9999'])
  })
})

describe('the order of times', () => {
  it('reads a time as its moment, and an unreadable one as none', () => {
    expect(instantOf('2026-01-10T09:00:00Z')).toBe(Date.parse('2026-01-10T09:00:00Z'))
    for (const bad of BAD) expect(instantOf(bad), bad).toBeUndefined()
  })

  it('puts the newest first and an unreadable time last, never first and never as now', () => {
    const times = ['x', '2026-01-10T09:00:00Z', '', '2026-01-10T11:00:00Z', '2026-13-45T25:00:00Z', '2026-01-10T10:00:00Z']
    expect(times.toSorted(compareNewestFirst)).toEqual(['2026-01-10T11:00:00Z', '2026-01-10T10:00:00Z', '2026-01-10T09:00:00Z', 'x', '', '2026-13-45T25:00:00Z'])
    expect(compareNewestFirst('x', 'y')).toBe(0)
  })
})
