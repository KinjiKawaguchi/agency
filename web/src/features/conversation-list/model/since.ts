import type { Formatters } from '@/i18n/format'
import { instantOf } from '@/i18n/instant'
import type { Locale } from '@/i18n/locale'

const HOUR = 3_600_000
const DAY = 24 * HOUR
const WEEK_DAYS = 7

interface Said {
  fmt: Pick<Formatters, 'relative' | 'dayWithYear'>
  locale: Locale
  justNow: string
  yesterday: string
}

const made = new Map<string, Intl.DateTimeFormat>()

/** Each format is made once for a locale: making one takes a slow device some milliseconds, and every row asks. */
function formatOf(locale: Locale, kind: 'weekday' | 'day'): Intl.DateTimeFormat {
  const key = `${locale} ${kind}`
  const kept = made.get(key)
  if (kept !== undefined) return kept
  const format = new Intl.DateTimeFormat(locale, kind === 'weekday' ? { weekday: 'long' } : { month: 'short', day: 'numeric' })
  made.set(key, format)
  return format
}

const midnight = (moment: number): number => new Date(moment).setHours(0, 0, 0, 0)

/** How many midnights of the viewer's clock lie between two moments (a day made shorter or longer by the clock change is still one). */
const daysBetween = (from: number, to: number): number => Math.round((midnight(to) - midnight(from)) / DAY)

/**
 * When the last thing of a chat was written: "just now", "5 minutes ago", "2 hours ago" earlier today, "Yesterday", "Monday" within the week, then "Nov 25", with the year in
 * another year. A time that cannot be read is said as not known.
 */
export function since(iso: string, { fmt, locale, justNow, yesterday }: Said, now: number = Date.now()): string {
  const moment = instantOf(iso)
  if (moment === undefined || Math.abs(moment - now) < HOUR) return fmt.relative(iso, justNow)
  const days = daysBetween(moment, now)
  if (days === 0) return fmt.relative(iso, justNow)
  if (days === 1) return yesterday
  if (days > 1 && days < WEEK_DAYS) return formatOf(locale, 'weekday').format(moment)
  if (new Date(moment).getFullYear() !== new Date(now).getFullYear()) return fmt.dayWithYear(iso)
  return formatOf(locale, 'day').format(moment)
}
