import type { Formatters } from '@/i18n/format'
import { instantOf } from '@/i18n/instant'
import type { Locale } from '@/i18n/locale'

const DAY = 24 * 3_600_000

interface Said {
  fmt: Pick<Formatters, 'clock'>
  locale: Locale
}

/** "Today" or "Yesterday" as the language of the page says it, with its first letter large. */
function dayWord(days: 0 | -1, locale: Locale): string {
  const word = new Intl.RelativeTimeFormat(locale, { numeric: 'auto' }).format(days, 'day')
  return `${word.charAt(0).toLocaleUpperCase(locale)}${word.slice(1)}`
}

const midnight = (moment: number): number => new Date(moment).setHours(0, 0, 0, 0)

/**
 * When an entry of a chat was written, as it is said over the entries after a pause: "Today 9:12", "Yesterday 18:20", "Dec 22 15:10", with the year in another year. A time that
 * cannot be read is said as not known.
 */
export function saidAt(iso: string, { fmt, locale }: Said, now: number = Date.now()): string {
  const clock = fmt.clock(iso)
  const moment = instantOf(iso)
  if (moment === undefined) return clock
  // Midnights of the viewer's clock between the two: a day made shorter or longer by the clock change is still one.
  const days = Math.round((midnight(now) - midnight(moment)) / DAY)
  if (days === 0 || days === 1) return `${dayWord(days === 0 ? 0 : -1, locale)} ${clock}`
  const year = new Date(moment).getFullYear() === new Date(now).getFullYear() ? {} : { year: 'numeric' as const }
  return `${new Date(moment).toLocaleDateString(locale, { month: 'short', day: 'numeric', ...year })} ${clock}`
}
