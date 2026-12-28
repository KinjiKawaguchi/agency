import type { Funding } from '../api/clientApi'

/** The windows that run now: a reading from before the reset says nothing of them. */
const running = (source: Funding, now: number) => source.windows.filter((one) => Date.parse(one.resetsAt) > now)
const runsOut = (source: Funding, now: number): boolean => running(source, now).some((one) => one.forecast?.fullAt !== undefined || one.utilization >= 100)
const mostUsed = (source: Funding, now: number): number => Math.max(-1, ...running(source, now).map((one) => one.utilization))

/** At first two subscriptions, or as many as run out before their reset; the ones that do come first, then the most used. */
export function inOrder(sources: readonly Funding[], now: number): { first: readonly Funding[]; rest: readonly Funding[] } {
  const sorted = sources.toSorted((a, b) => Number(runsOut(b, now)) - Number(runsOut(a, now)) || mostUsed(b, now) - mostUsed(a, now))
  const count = Math.max(2, sources.filter((one) => runsOut(one, now)).length)
  return { first: sorted.slice(0, count), rest: sorted.slice(count) }
}
