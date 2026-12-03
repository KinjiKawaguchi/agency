import type { Waiting } from '../desk/useWaitingCount'

/**
 * What the count of a main entry is: still being asked, not readable (a team or the node did not answer, so no number is shown, not even a lower bound that would look
 * like a real count), or known. A count that is 0 is known and shows nothing.
 */
export type NavCount = { status: 'loading' } | { status: 'unreadable' } | { status: 'known'; count: number }

/** The most a badge writes as a number; more reads "99+" (the entry's accessible name keeps the real number). */
export const MOST_SHOWN = 99

export const shownCount = (count: number): string => (count > MOST_SHOWN ? `${MOST_SHOWN}+` : String(count))

/** The requests waiting for the viewer, as the count of the inbox. */
export const countOfWaiting = (waiting: Waiting): NavCount => (waiting.status === 'unknown' ? { status: 'unreadable' } : waiting)

/**
 * The accessible name of an entry that carries a count: the word alone when there is nothing to say, the word and the real number for a known one, and the word and
 * why there is no number for one that cannot be read. A count still being asked adds nothing: no 0 and no "loading".
 */
export function entryName(word: string, count: NavCount, says: { known: (count: number) => string; unreadable: string }): string | undefined {
  if (count.status === 'unreadable') return `${word}, ${says.unreadable}`
  return count.status === 'known' && count.count > 0 ? `${word}, ${says.known(count.count)}` : undefined
}
