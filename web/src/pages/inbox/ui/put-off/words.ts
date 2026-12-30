import type { RequestHold } from '@/api/clientApi'
import type { Formatters } from '@/i18n/format'
import type { Messages } from '@/i18n/en'
import { instantOf } from '@/i18n/instant'
import { daysUntil } from './times'
import '@/i18n/areas/putOff'

/** A moment as it is said of a hold: today and tomorrow by their names, any other day by its date. */
export function timeWord(t: Messages, fmt: Formatters, at: string, now: Date): string {
  const moment = instantOf(at)
  const days = moment === undefined ? undefined : daysUntil(new Date(moment), now)
  if (days === 0) return t.putOff.today(fmt.clock(at))
  return days === 1 ? t.putOff.tomorrow(fmt.clock(at)) : fmt.dateTime(at)
}

/** What a held request says in a list: until when, or that no time was set. */
export const heldWords = (t: Messages, fmt: Formatters, { until }: Omit<RequestHold, 'at'> & { at?: string }, now: Date): string => (until === undefined ? t.putOff.held : t.putOff.heldUntil(timeWord(t, fmt, until, now)))
