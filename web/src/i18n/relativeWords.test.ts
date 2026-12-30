import { createFormatters } from './format'
import { LOCALES } from './locale'

const NOW = Date.parse('2026-01-10T12:00:00Z')
const MINUTE = 60_000
const HOUR = 60 * MINUTE
const DAY = 24 * HOUR

// Every count a relative time is written with: the minutes under an hour, the hours under two days, and the days after that, for more than ten years.
const SPANS = [
  { unit: 'minute', size: MINUTE, first: 1, last: 59 },
  { unit: 'hour', size: HOUR, first: 1, last: 47 },
  { unit: 'day', size: DAY, first: 2, last: 4000 },
] as const

describe('the words of a relative time', () => {
  it.each(LOCALES)('are those of the language for every count, before now and after it, in Japanese with no space after the number (%s)', (locale) => {
    const fmt = createFormatters(locale, () => NOW)
    const language = new Intl.RelativeTimeFormat(locale, { numeric: 'auto' })
    const counts = SPANS.flatMap(({ unit, size, first, last }) => Array.from({ length: last - first + 1 }, (_, index) => ({ unit, size, count: first + index })))
    const signed = counts.flatMap((one) => [one, { ...one, count: -one.count }])
    expect(signed).toHaveLength(2 * (59 + 47 + 3999))
    expect(signed.map(({ size, count }) => fmt.relative(new Date(NOW + count * size).toISOString(), 'now'))).toEqual(signed.map(({ unit, count }) => (locale === 'ja' ? language.format(count, unit).replace(/(\d) /, '$1') : language.format(count, unit))))
  })

  it.each(LOCALES)('have numbers as the language writes them (%s)', (locale) => {
    const { integer } = createFormatters(locale)
    const language = new Intl.NumberFormat(locale)
    const numbers = [...Array.from({ length: 1100 }, (_, index) => index), 12_345, 1_234_567, -1, -1000, 0.5, 0.12345, 999.5, 1000.25]
    expect(numbers.map(integer)).toEqual(numbers.map((one) => language.format(one)))
  })

  it('round to the nearest count, as before', () => {
    const { relative } = createFormatters('en', () => NOW)
    const ago = (ms: number): string => relative(new Date(NOW - ms).toISOString(), 'now')
    expect([ago(89_000), ago(91_000), ago(HOUR - 1), ago(2 * DAY - 1)]).toEqual(['1 minute ago', '2 minutes ago', '60 minutes ago', '48 hours ago'])
  })

  it.each([
    ['en', '2 weeks ago', '3 months ago'],
    ['ja', '2週間前', '3か月前'],
  ] as const)('can show weeks and months for longer spans (%s)', (locale, weeks, months) => {
    const { relative } = createFormatters(locale, () => NOW)
    expect(relative(new Date(NOW - 15 * DAY).toISOString(), 'now', 'month')).toBe(weeks)
    expect(relative(new Date(NOW - 86 * DAY).toISOString(), 'now', 'month')).toBe(months)
  })
})
