import type { Formatters } from '@/i18n/format'
import { instantOf } from '@/i18n/instant'

const DAY = 86_400_000
const midnight = (moment: number): number => new Date(moment).setHours(0, 0, 0, 0)
const two = (value: number): string => String(value).padStart(2, '0')

interface Said {
  fmt: Pick<Formatters, 'dayWithYear' | 'shortDate'>
  today: string
  yesterday: string
}

/** The heading over a day: today, yesterday, then "Dec 20", with the year in another year. Days are those of the viewer's clock; one that is still to come there is said by its date. */
export function dayName(at: string, { fmt, today, yesterday }: Said, now: number = Date.now()): string {
  const moment = instantOf(at)
  if (moment === undefined) return fmt.dayWithYear(at)
  // A day that the clock change makes shorter or longer is still one.
  const days = Math.round((midnight(now) - midnight(moment)) / DAY)
  if (days === 0) return today
  if (days === 1) return yesterday
  const day = new Date(moment)
  if (day.getFullYear() !== new Date(now).getFullYear()) return fmt.dayWithYear(at)
  return fmt.shortDate(`${day.getFullYear()}-${two(day.getMonth() + 1)}-${two(day.getDate())}`)
}
