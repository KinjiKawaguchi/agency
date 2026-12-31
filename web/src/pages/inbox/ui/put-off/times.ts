/** When a request that is put off comes back: in three hours, on the next morning, on the next Monday's, or when the viewer brings it back. */
export type HoldChoice = 'hours' | 'tomorrow' | 'monday' | 'open'

export interface HoldTime {
  choice: HoldChoice
  /** The moment it comes back; none for the one without a time. */
  at: Date | undefined
}

const HOURS = 3
const MORNING = 9
const MONDAY = 1
const DAYS = 7

/** A morning so many days after `now`, by the clock of this device, also over a change of its time. */
const morningIn = (days: number, now: Date): Date => new Date(now.getFullYear(), now.getMonth(), now.getDate() + days, MORNING)

/** The times that are offered at `now`. On a Sunday the next morning is Monday's, and is offered once. */
export function holdTimes(now: Date): readonly HoldTime[] {
  const toMonday = (MONDAY - now.getDay() + DAYS) % DAYS || DAYS
  return [
    { choice: 'hours', at: new Date(now.getTime() + HOURS * 60 * 60 * 1000) },
    { choice: 'tomorrow', at: morningIn(1, now) },
    ...(toMonday === 1 ? [] : [{ choice: 'monday' as const, at: morningIn(toMonday, now) }]),
    { choice: 'open', at: undefined },
  ]
}

/** How many calendar days after `now` a moment is, by the clock of this device. */
export function daysUntil(moment: Date, now: Date): number {
  const dayOf = (one: Date): number => Date.UTC(one.getFullYear(), one.getMonth(), one.getDate())
  return Math.round((dayOf(moment) - dayOf(now)) / (24 * 60 * 60 * 1000))
}
