import type { Messages } from '@/i18n/en'
import type { OutboxEntry } from '@/entities/outbox'

const MINUTE = 60_000

/** The words for when a kept entry is tried next, or null when it is due now (or has no next try). */
export function nextTryIn(entry: Pick<OutboxEntry, 'nextAt'>, t: Messages, relative: (at: string, justNow: string) => string, now: number = Date.now()): string | null {
  if (entry.nextAt === undefined) return null
  const untilRetry = Date.parse(entry.nextAt) - now
  if (untilRetry <= 0) return null
  return untilRetry < MINUTE ? t.desk.recent.underMinute : relative(entry.nextAt, t.time.justNow)
}
