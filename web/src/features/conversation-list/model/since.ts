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
  if (days > 1 && days < WEEK_DAYS) return new Date(moment).toLocaleDateString(locale, { weekday: 'long' })
  if (new Date(moment).getFullYear() !== new Date(now).getFullYear()) return fmt.dayWithYear(iso)
  return new Date(moment).toLocaleDateString(locale, { month: 'short', day: 'numeric' })
}
