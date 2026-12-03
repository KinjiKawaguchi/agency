import type { UseQueryResult } from '@tanstack/react-query'
import { useMemo } from 'react'
import { complete, loading, partial, readingOfParts, unreadable, type Reading } from './reading'

/** The part of a TanStack result a reading is made from (a `UseQueryResult` has it, and so has a plain object in a test). */
type Result<T> = Pick<UseQueryResult<T, Error>, 'data' | 'error' | 'status'> & { isPlaceholderData?: boolean }

/**
 * What a read has shown so far, as a reading. An answer is `complete`, and a failure after an answer keeps it as `complete` with `refreshFailed` (what was read is still
 * true as of then, and the screen says the next read failed). An answer that is only `placeholderData` (the last period's, while this one is asked) is not the answer to what
 * was asked: it is `partial`, so a screen may keep drawing it but a count of it is not a count. No answer yet is `loading`, and a failure with nothing read is `unreadable`.
 */
export function readingOfQuery<T>(result: Result<T>): Reading<T> {
  if (result.data !== undefined) {
    if (result.isPlaceholderData === true) return partial(result.data, [{ part: 'the one asked', state: 'loading' }])
    return complete(result.data, result.error === null ? undefined : result.error.message)
  }
  if (result.status === 'error' && result.error !== null) return unreadable([{ why: result.error.message, cause: result.error }])
  return loading()
}

/** `readingOfQuery`, kept the same object while the read has not changed. */
export function useReading<T>(result: Result<T>): Reading<T> {
  const { data, error, status, isPlaceholderData } = result
  // The result object is new on every render; what a reading is made of is these four.
  return useMemo(() => readingOfQuery<T>({ data, error, status, ...(isPlaceholderData === undefined ? {} : { isPlaceholderData }) }), [data, error, status, isPlaceholderData])
}

/**
 * The reading of reads that are the parts of one (`useQueries`, a team each): whole only when every one is; see `readingOfParts`. It is worked out each render, since the
 * parts are few and may change in number; a screen that needs the same object across renders keeps it with `useMemo` on what it reads.
 */
export function useReadings<Part, T>(parts: readonly { part: Part; result: Result<T> }[]): Reading<readonly { part: Part; value: T }[], Part> {
  return readingOfParts(parts.map(({ part, result }) => ({ part, reading: readingOfQuery(result) })))
}
