import type { UseQueryResult } from '@tanstack/react-query'
import { useMemo } from 'react'
import { complete, loading, partial, readingOfParts, unreadable, type Reading } from './reading'

/** The part of a TanStack result a reading is made from (a `UseQueryResult` has it, and so has a plain object in a test). */
type Result<T> = Pick<UseQueryResult<T, Error>, 'data' | 'error' | 'isPlaceholderData'>

/** What a placeholder answer is missing: the answer to the question that was asked. */
export const PLACEHOLDER_PART = 'the one asked'

/**
 * What a read has shown so far, as a reading. An answer is `complete`, and a failure after an answer keeps it as `complete` with `refreshFailed` (what was read is still
 * true as of then, and the screen says the next read failed). An answer that is only `placeholderData` (the last period's, while this one is asked) is not the answer to what
 * was asked: it is `partial`, so a screen may keep drawing it but a count of it is not a count. No answer yet is `loading`, and a failure with nothing read is `unreadable`.
 */
export function readingOfQuery<T>({ data, error, isPlaceholderData }: Result<T>): Reading<T> {
  if (data !== undefined) {
    if (isPlaceholderData) return partial(data, [{ part: PLACEHOLDER_PART, state: 'loading' }])
    return complete(data, error === null ? undefined : error.message)
  }
  if (error !== null) return unreadable([{ why: error.message, cause: error }])
  return loading()
}

/** `readingOfQuery`, kept the same object while the read has not changed. */
export function useReading<T>({ data, error, isPlaceholderData }: Result<T>): Reading<T> {
  // The result object is new on every render; what a reading is made of is these three.
  return useMemo(() => readingOfQuery<T>({ data, error, isPlaceholderData }), [data, error, isPlaceholderData])
}

/**
 * The reading of reads that are the parts of one (`useQueries`, a team each): whole only when every one is; see `readingOfParts`. It is worked out each render, since the
 * parts are few and may change in number; a screen that needs the same object across renders keeps it with `useMemo` on what it reads.
 */
export function useReadings<Part, T>(parts: readonly { part: Part; result: Result<T> }[]): Reading<readonly { part: Part; value: T }[], Part> {
  return readingOfParts(parts.map(({ part, result }) => ({ part, reading: readingOfQuery(result) })))
}
