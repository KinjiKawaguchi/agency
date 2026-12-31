import { BUCKET_BOUNDS_MS } from '@/api/metricsApi'
import { useI18n } from '@/i18n'
import type { Bound } from '../model/latency'
import '@/i18n/areas/latency'

const LAST_BOUND_MS = BUCKET_BOUNDS_MS.at(-1)!

/** How long a time is drawn: one beyond the last step is drawn just past it, as nothing says how long it was. */
export const lengthOf = (time: Bound): number => (time.kind === 'beyond' ? LAST_BOUND_MS + 1 : time.ms)

/** A time in words: the upper edge of the step it fell in, or that it is over the last one. The page says once, behind its ⓘ, that a time is such an edge. */
export function useTimes(): { ms: (value: number) => string; time: (value: Bound) => string; hour: (at: number) => string } {
  const { t, fmt, locale } = useI18n()
  const ms = (value: number): string => t.latency.ms(fmt.integer(value))
  return {
    ms,
    time: (value) => (value.kind === 'beyond' ? t.latency.slowerThan(fmt.integer(LAST_BOUND_MS / 1000)) : ms(value.ms)),
    hour: (at) => {
      const onTheHour = new Date(at).getMinutes() === 0
      const time = new Intl.DateTimeFormat(locale, { month: 'short', day: 'numeric', hour: 'numeric', minute: onTheHour ? undefined : '2-digit' }).format(at)
      return onTheHour ? t.latency.hourFrom(time) : time
    },
  }
}
