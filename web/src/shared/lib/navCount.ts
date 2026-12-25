/** How many of something wait, as a screen reads it from the node: `unknown` when a team or the node did not answer. */
export type Waiting = { status: 'loading' } | { status: 'unknown' } | { status: 'known'; count: number }

/**
 * What the count of a main entry is: still being asked, not readable (a team or the node did not answer, so no number is shown, not even a lower bound that would look
 * like a real count), known, or none to give (the node keeps no count for this entry). A count that is 0 is known and shows nothing; `none` shows nothing either and is
 * not a 0.
 */
export type NavCount = { status: 'loading' } | { status: 'unreadable' } | { status: 'known'; count: number } | { status: 'none' }

/** The most a badge writes as a number; more reads "99+" (the entry's accessible name keeps the real number). */
export const MOST_SHOWN = 99

export const shownCount = (count: number): string => (count > MOST_SHOWN ? `${MOST_SHOWN}+` : String(count))

/** The requests waiting for the viewer, as the count of the inbox. */
export const countOfWaiting = (waiting: Waiting): NavCount => (waiting.status === 'unknown' ? { status: 'unreadable' } : waiting)

/**
 * The accessible name of an entry that carries a count: the word alone when there is nothing to say, the word and the real number for a known one, and the word and
 * why there is no number for one that cannot be read. A count still being asked adds nothing: no 0 and no "loading".
 */
export function entryName(word: string, count: NavCount, says: { known: (count: number) => string; unreadable: string; join?: string }): string | undefined {
  const join = says.join ?? ', '
  if (count.status === 'unreadable') return `${word}${join}${says.unreadable}`
  return count.status === 'known' && count.count > 0 ? `${word}${join}${says.known(count.count)}` : undefined
}
