import { instantOf } from '@/i18n/instant'

const DAY = 86_400_000
const WEEK = 7 * DAY
const MONTH = 30 * DAY

export function deviceAge(
  iso: string,
  relative: (iso: string, justNow: string) => string,
  longAge: (size: number, unit: 'week' | 'month', isPast: boolean) => string,
  now = Date.now(),
): string {
  const addedAt = instantOf(iso)
  if (addedAt === undefined) return relative(iso, '')
  const delta = addedAt - now
  const age = Math.abs(delta)
  if (age < WEEK) return relative(iso, '')
  const unit = age >= MONTH ? 'month' : 'week'
  const size = Math.abs(Math.round(delta / (unit === 'month' ? MONTH : WEEK)))
  return longAge(size, unit, delta < 0)
}
