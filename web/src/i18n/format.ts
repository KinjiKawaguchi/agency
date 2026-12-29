import { time as enTime } from './en/shell'
import { time as jaTime } from './ja/shell'
import { instantOf } from './instant'
import type { Locale } from './locale'

const MINUTE = 60_000
const HOUR = 60 * MINUTE
const DAY = 24 * HOUR

export interface Formatters {
  /** Whether a time the node gave can be read. A line built around a time ("You wrote <time>") says the word of an unreadable one alone, as the formatters say it. */
  isTime: (iso: string) => boolean
  /** "3 hours ago", "in 2 days". Falls back to `justNow` under a minute. */
  relative: (iso: string, justNow: string) => string
  /** When a thing of a list happened: `justNow` under a minute, "5 minutes ago", "2 hours ago" earlier today, "Yesterday", "Monday" within the week, then "Nov 25", with the year in another year. */
  since: (iso: string, justNow: string) => string
  /** What is left until a time, in two units at most: "3 days 2 hours" (ja "3 日 2 時間") from a day on, "5 hours 5 minutes" under it; "0 minutes" for a time that has come. */
  remaining: (iso: string) => string
  /** How long ago, in the fewest words: "20 min", "3 hr", "2 days" (ja "20 分"); `justNow` under a minute. For a row that has no room for a sentence. */
  short: (iso: string, justNow: string) => string
  /** "Nov 25, 2:02 PM" (every formatter of a time says the catalog's `time.unknown` for a time that cannot be read, never the string it was given) */
  dateTime: (iso: string) => string
  /** "2:02 PM" */
  clock: (iso: string) => string
  /** "Tue, Nov 25" */
  day: (iso: string) => string
  /** 12,345 */
  integer: (value: number) => string
  /** $1,234, $12, or $0.42 */
  money: (usd: number) => string
  /** 1.2K, 3.4M, or 5.67B */
  compact: (value: number) => string
  /** "62%" from 62 */
  percent: (value: number) => string
  /** "Nov 25" from `YYYY-MM-DD` */
  shortDate: (date: string) => string
  /** "Mar 31, 2027" from `YYYY-MM-DD`: a day with its year, for a date that may be far off */
  calendarDate: (date: string) => string
  /** "Dec 4, 2026" from a moment: its day with the year, in the viewer's time zone */
  dayWithYear: (iso: string) => string
}

/** Makes a format when it is first used, and keeps it: each takes a slow device some milliseconds, and a screen uses only a few. */
function onFirstUse<Format>(make: () => Format): () => Format {
  let made: Format | undefined
  return () => (made ??= make())
}

export function createFormatters(locale: Locale, now: () => number = Date.now): Formatters {
  const shortFormat = (unit: 'minute' | 'hour' | 'day') => new Intl.NumberFormat(locale, { style: 'unit', unit, unitDisplay: 'short' })
  const longFormat = (unit: 'minute' | 'hour' | 'day') => new Intl.NumberFormat(locale, { style: 'unit', unit, unitDisplay: 'long' })
  const dateTimeFormat = onFirstUse(() => new Intl.DateTimeFormat(locale, { month: 'short', day: 'numeric', hour: 'numeric', minute: '2-digit' }))
  const clockFormat = onFirstUse(() => new Intl.DateTimeFormat(locale, { hour: 'numeric', minute: '2-digit' }))
  const dayFormat = onFirstUse(() => new Intl.DateTimeFormat(locale, { weekday: 'short', month: 'short', day: 'numeric' }))
  const numberFormat = onFirstUse(() => new Intl.NumberFormat(locale))
  const shortDateFormat = onFirstUse(() => new Intl.DateTimeFormat(locale, { month: 'short', day: 'numeric', timeZone: 'UTC' }))
  const calendarDateFormat = onFirstUse(() => new Intl.DateTimeFormat(locale, { year: 'numeric', month: 'short', day: 'numeric', timeZone: 'UTC' }))
  const dayWithYearFormat = onFirstUse(() => new Intl.DateTimeFormat(locale, { year: 'numeric', month: 'short', day: 'numeric' }))
  const weekdayFormat = onFirstUse(() => new Intl.DateTimeFormat(locale, { weekday: 'long' }))
  const monthDayFormat = onFirstUse(() => new Intl.DateTimeFormat(locale, { month: 'short', day: 'numeric' }))

  const { unknown, fromNow, yesterday } = locale === 'ja' ? jaTime : enTime
  /** The formatted time, or the word for one that cannot be read. */
  const when = (iso: string, format: (moment: number) => string): string => {
    const moment = instantOf(iso)
    return moment === undefined ? unknown : format(moment)
  }
  /** A number as the language writes it. Under a thousand that is its digits alone, in both languages: the first format that a page makes takes the longest, and no number of the inbox needs one. */
  const integer = (value: number): string => (Number.isInteger(value) && value >= 0 && value < 1000 ? String(value) : numberFormat().format(value))
  /** The words of `Intl.RelativeTimeFormat` from the catalog, for the same reason. */
  const relative = (delta: number, unitSize: number, unit: 'minute' | 'hour' | 'day'): string => {
    const size = Math.abs(Math.round(delta / unitSize))
    return fromNow(size, integer(size), unit, delta < 0)
  }
  const dayStart = (date: string): string => `${date}T00:00:00Z`
  /** How many midnights of the viewer's clock lie between two moments (a day made shorter or longer by the clock change is still one). */
  const daysBetween = (from: number, to: number): number => Math.round((new Date(to).setHours(0, 0, 0, 0) - new Date(from).setHours(0, 0, 0, 0)) / DAY)
  const since = (moment: number, justNow: string): string => {
    const delta = moment - now()
    if (Math.abs(delta) < MINUTE) return justNow
    if (Math.abs(delta) < HOUR) return relative(delta, MINUTE, 'minute')
    const days = daysBetween(moment, now())
    if (days === 0) return relative(delta, HOUR, 'hour')
    if (days === 1) return yesterday
    if (days > 1 && days < 7) return weekdayFormat().format(moment)
    return new Date(moment).getFullYear() === new Date(now()).getFullYear() ? monthDayFormat().format(moment) : dayWithYearFormat().format(moment)
  }

  return {
    isTime: (iso) => instantOf(iso) !== undefined,
    relative: (iso, justNow) =>
      when(iso, (moment) => {
        const delta = moment - now()
        const size = Math.abs(delta)
        if (size < MINUTE) return justNow
        if (size < HOUR) return relative(delta, MINUTE, 'minute')
        if (size < 2 * DAY) return relative(delta, HOUR, 'hour')
        return relative(delta, DAY, 'day')
      }),
    since: (iso, justNow) => when(iso, (moment) => since(moment, justNow)),
    remaining: (iso) =>
      when(iso, (moment) => {
        const left = Math.max(0, moment - now())
        const [big, small] = left >= DAY ? (['day', 'hour'] as const) : (['hour', 'minute'] as const)
        const bigSize = big === 'day' ? DAY : HOUR
        const smallSize = small === 'hour' ? HOUR : MINUTE
        const bigCount = Math.floor(left / bigSize)
        const smallCount = Math.floor((left % bigSize) / smallSize)
        const parts = [...(bigCount > 0 ? [longFormat(big).format(bigCount)] : []), ...(smallCount > 0 ? [longFormat(small).format(smallCount)] : [])]
        return parts.length > 0 ? parts.join(' ') : longFormat('minute').format(left > 0 ? 1 : 0)
      }),
    short: (iso, justNow) =>
      when(iso, (moment) => {
        const size = Math.abs(moment - now())
        if (size < MINUTE) return justNow
        if (size < HOUR) return shortFormat('minute').format(Math.round(size / MINUTE))
        if (size < 2 * DAY) return shortFormat('hour').format(Math.round(size / HOUR))
        return shortFormat('day').format(Math.round(size / DAY))
      }),
    dateTime: (iso) => when(iso, (moment) => dateTimeFormat().format(moment)),
    clock: (iso) => when(iso, (moment) => clockFormat().format(moment)),
    day: (iso) => when(iso, (moment) => dayFormat().format(moment)),
    integer,
    money: (usd) => `$${usd >= 1000 ? numberFormat().format(Math.round(usd)) : usd >= 10 ? usd.toFixed(0) : usd.toFixed(2)}`,
    compact: (value) =>
      value >= 1e9 ? `${(value / 1e9).toFixed(2)}B` : value >= 1e6 ? `${(value / 1e6).toFixed(1)}M` : value >= 1e3 ? `${(value / 1e3).toFixed(1)}K` : String(Math.round(value)),
    percent: (value) => `${Math.round(value)}%`,
    shortDate: (date) => when(dayStart(date), (moment) => shortDateFormat().format(moment)),
    calendarDate: (date) => when(dayStart(date), (moment) => calendarDateFormat().format(moment)),
    dayWithYear: (iso) => when(iso, (moment) => dayWithYearFormat().format(moment)),
  }
}
