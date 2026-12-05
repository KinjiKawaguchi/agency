import type { OutboxEntry } from './entry'

/**
 * Where the sentence that sending waits for a sign-in is said, for the kept decisions of one surface (the sending tray, the recent decisions): once at the head of the group when
 * several wait together, or on the row when one stands alone, and nowhere when the sign-in is not gone. A decision that has stopped is not waiting for anything.
 */
export type PauseSaid = { waiting: number; where: 'none' | 'row' | 'head' }

export function pauseSaid(isPaused: boolean, entries: readonly OutboxEntry[]): PauseSaid {
  const waiting = isPaused ? entries.filter((entry) => entry.phase !== 'failed').length : 0
  return { waiting, where: waiting === 0 ? 'none' : waiting === 1 ? 'row' : 'head' }
}

/** Whether a row waits for the sign-in. */
export const isWaitingForSignIn = (isPaused: boolean, entry: OutboxEntry): boolean => isPaused && entry.phase !== 'failed'
