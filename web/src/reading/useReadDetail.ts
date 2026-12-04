import { useQuery, type QueryKey, type UseQueryOptions } from '@tanstack/react-query'
import type { Reading } from './reading'
import { useReading } from './useReading'

/** What a read has shown, with what a reading does not keep: the failure itself while an answer is held, and when the last answer and the last failure came. */
export interface ReadDetail<T> {
  reading: Reading<T>
  /** The failure of the last read, also while an answer is held (the reading then says only its words, as `refreshFailed`); nothing when the last read worked. */
  failure: Error | undefined
  /** When the last answer was read (0 before one): a change the owner waits for is shown until an answer newer than the owner's own comes. */
  readAt: number
  /** When the last read failed (0 if none has): a read that went again after a failure is pending, and this says it failed before. */
  failedAt: number
}

/**
 * A read, as a reading, for a screen that must tell a refusal from an outage even while it holds an answer (a refusal at any time takes a part away), or that acts on when
 * the answer was read. A screen that needs neither reads through `useRead`.
 */
export function useReadDetail<T, Key extends QueryKey = QueryKey>(options: UseQueryOptions<T, Error, T, Key>): ReadDetail<T> {
  const result = useQuery(options)
  const reading = useReading(result)
  return { reading, failure: result.error ?? undefined, readAt: result.dataUpdatedAt, failedAt: result.errorUpdatedAt }
}
