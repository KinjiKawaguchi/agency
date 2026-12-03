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
    for (const read of [fmt.relative(bad, 'now'), fmt.short(bad, 'now'), fmt.dateTime(bad), fmt.clock(bad), fmt.day(bad), fmt.shortDate(bad), fmt.calendarDate(bad)]) {
      expect(read).toBe(word)
      expect(read).not.toContain(bad === '' ? 'never' : bad)
    }
  })

  it('says it is not a time, and a time is one', () => {
    for (const bad of BAD) expect(fmt.isTime(bad)).toBe(false)
    expect(fmt.isTime('2026-01-10T09:00:00Z')).toBe(true)
    expect(fmt.isTime('2026-01-10T09:00:00+09:00')).toBe(true)
  })

  it('leaves a time that can be read as it was, and a time in the far future as now', () => {
    expect(fmt.relative('2026-01-10T11:59:40Z', 'now')).toBe('now')
    expect(fmt.relative('2026-01-10T12:00:40Z', 'now')).toBe('now')
    expect(fmt.relative('2026-01-10T09:00:00Z', 'now')).not.toBe(word)
    expect(fmt.dateTime('2026-01-10T09:00:00Z')).not.toBe(word)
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
